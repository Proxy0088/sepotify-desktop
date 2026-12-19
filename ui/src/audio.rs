use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{AnalyserNode, AudioContext, HtmlAudioElement, MediaElementAudioSourceNode};

struct AudioGraph {
    ctx: AudioContext,
    _source: MediaElementAudioSourceNode,
    analyser: AnalyserNode,
}

thread_local! {
    static AUDIO_GRAPH: RefCell<Option<AudioGraph>> = const { RefCell::new(None) };
    static PENDING_SEEK: RefCell<Option<f64>> = const { RefCell::new(None) };
}

#[derive(Clone)]
pub struct AudioController {
    el: HtmlAudioElement,
}

impl AudioController {
    pub fn new(
        on_time: impl Fn(f64, f64) + 'static,
        on_ended: impl Fn() + 'static,
        on_error: impl Fn(u16, String) + 'static,
    ) -> Self {
        let el = HtmlAudioElement::new().expect("create audio element");
        el.set_preload("auto");
        el.set_cross_origin(Some("anonymous"));

        let el_time = el.clone();
        let time_cb = Closure::<dyn FnMut()>::new(move || {
            let waiting_seek = PENDING_SEEK.with(|cell| cell.borrow().is_some());
            if waiting_seek {
                return;
            }
            let cur = el_time.current_time();
            let dur = el_time.duration();
            on_time(
                if cur.is_finite() { cur } else { 0.0 },
                if dur.is_finite() { dur } else { 0.0 },
            );
        });
        let _ = el.add_event_listener_with_callback("timeupdate", time_cb.as_ref().unchecked_ref());
        time_cb.forget();

        let ended_cb = Closure::<dyn FnMut()>::new(move || {
            on_ended();
        });
        let _ = el.add_event_listener_with_callback("ended", ended_cb.as_ref().unchecked_ref());
        ended_cb.forget();

        let el_meta = el.clone();
        let meta_cb = Closure::<dyn FnMut()>::new(move || {
            PENDING_SEEK.with(|cell| {
                if let Some(sec) = cell.borrow_mut().take() {
                    if sec > 0.5 {
                        el_meta.set_current_time(sec);
                    }
                }
            });
        });
        let _ = el.add_event_listener_with_callback("loadedmetadata", meta_cb.as_ref().unchecked_ref());
        meta_cb.forget();

        let el_err = el.clone();
        let err_cb = Closure::<dyn FnMut()>::new(move || {
            let (code, msg) = el_err
                .error()
                .map(|e| (e.code(), e.message()))
                .unwrap_or((0, String::new()));
            on_error(code, msg);
        });
        let _ = el.add_event_listener_with_callback("error", err_cb.as_ref().unchecked_ref());
        err_cb.forget();

        Self { el }
    }

    fn ensure_analyser(&self) {
        AUDIO_GRAPH.with(|cell| {
            let mut guard = cell.borrow_mut();
            if let Some(ref g) = *guard {
                let _ = g.ctx.resume();
                return;
            }
            if let Ok(ctx) = AudioContext::new() {
                if let (Ok(source), Ok(analyser)) = (
                    ctx.create_media_element_source(&self.el),
                    ctx.create_analyser(),
                ) {
                    analyser.set_fft_size(64);
                    analyser.set_smoothing_time_constant(0.76);
                    let _ = source.connect_with_audio_node(&analyser);
                    let _ = analyser.connect_with_audio_node(&ctx.destination());
                    let _ = ctx.resume();
                    *guard = Some(AudioGraph {
                        ctx,
                        _source: source,
                        analyser,
                    });
                }
            }
        });
    }

    pub fn read_frequency_bars(&self, out: &mut [u8; 21]) -> bool {
        AUDIO_GRAPH.with(|cell| {
            let guard = cell.borrow();
            let Some(ref g) = *guard else {
                return false;
            };
            let len = g.analyser.frequency_bin_count() as usize;
            if len == 0 {
                return false;
            }
            let mut bins = vec![0u8; len];
            g.analyser.get_byte_frequency_data(&mut bins);

            let has_signal = bins.iter().any(|&v| v > 2);
            const DIST_FROM_CENTER: [usize; 21] = [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
            const ENVELOPE: [f32; 11] = [1.0, 0.92, 0.82, 0.72, 0.62, 0.52, 0.42, 0.34, 0.26, 0.18, 0.12];

            for (i, &dist) in DIST_FROM_CENTER.iter().enumerate() {
                let bin_idx = (dist * 2).min(len - 1);
                let raw = bins[bin_idx] as f32 / 255.0;
                let shaped = raw * ENVELOPE[dist];
                let px = (3.0 + shaped * 35.0).round().clamp(3.0, 38.0) as u8;
                out[i] = px;
            }
            has_signal
        })
    }

    pub fn play_url(&self, url: &str) {
        self.play_url_at(url, 0.0);
    }

    pub fn play_url_at(&self, url: &str, start_sec: f64) {
        PENDING_SEEK.with(|cell| {
            *cell.borrow_mut() = if start_sec > 0.5 { Some(start_sec) } else { None };
        });
        self.el.set_cross_origin(Some("anonymous"));
        self.ensure_analyser();
        self.el.set_src(url);
        let _ = self.el.play();
    }

    pub fn play(&self) {
        self.ensure_analyser();
        let _ = self.el.play();
    }

    pub fn pause(&self) {
        let _ = self.el.pause();
    }

    pub fn seek(&self, seconds: f64) {
        self.el.set_current_time(seconds.max(0.0));
    }

    pub fn set_volume(&self, vol: f64) {
        self.el.set_volume(vol.clamp(0.0, 1.0));
    }
}
