use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use rust_glass::prelude::*;
use sepotify_core::{
    http::shared_client, local_library::scan_local_library, lyrics::get_lyrics,
    playback::PlaybackState, providers, proxy::LocalAudioProxy,
    storage::UserPreferencesStorage as Storage, youtube,
};
use sepotify_shared::{RepeatMode, Track, TrackLyrics, UserPreferences};
use souvlaki::{MediaControlEvent as MediaKey, MediaControls, MediaMetadata, MediaPlayback};
use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    sync::{mpsc, Arc},
    time::Duration,
};
mod view;

type Audio = Box<dyn Source<Item = f32> + Send>;
enum Event {
    Search(u64, Vec<Track>),
    Popular(Vec<Track>),
    Local(Vec<Track>),
    Sound(u64, Result<Audio, String>),
    Lyrics(u64, Option<TrackLyrics>),
    Picture(String, Option<image::RgbaImage>),
    Key(MediaKey),
}
#[derive(Clone, PartialEq)]
enum Page {
    Home,
    Explore,
    Library,
    Artists,
    Artist(String),
    Playlist(String),
    Likes,
    Queue,
    Settings,
    Login,
    NewList,
    Add,
    Focus,
}
struct Player {
    prefs: UserPreferences,
    store: Storage,
    proxy: Arc<LocalAudioProxy>,
    tx: mpsc::Sender<Event>,
    rx: mpsc::Receiver<Event>,
    media: Option<MediaControls>,
    stream: Option<OutputStream>,
    sink: Option<Sink>,
    pb: PlaybackState,
    volume: f32,
    generation: u64,
    loading: bool,
    lyrics: Option<TrackLyrics>,
    lyrics_open: bool,
    library: Vec<Track>,
    popular: Vec<Track>,
    results: Vec<Track>,
    query: String,
    search_id: u64,
    searching: bool,
    suggestions_open: bool,
    suggestion_index: usize,
    search_task: Option<tokio::task::JoinHandle<()>>,
    sound_task: Option<tokio::task::JoinHandle<()>>,
    source: usize,
    page: Page,
    collapsed: bool,
    offset: usize,
    pictures: HashMap<String, (ImageId, Color)>,
    pending: HashSet<String>,
    entry: String,
    selected: Option<Track>,
    track_menu: Option<(Track, Vec2)>,
    rotation: f32,
    trail: Vec<(Vec2, f64)>,
}
pub fn launch() -> Result<(), String> {
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let _enter = runtime.enter();
    let proxy = Arc::new(
        runtime
            .block_on(LocalAudioProxy::start())
            .map_err(|e| e.to_string())?,
    );
    let store = Storage::default_app_data();
    let prefs = store.load();
    youtube::set_cf_worker_url(&prefs.cf_worker_url);
    let (tx, rx) = mpsc::channel();
    let folders = prefs.custom_music_folders.clone();
    let sender = tx.clone();
    tokio::task::spawn_blocking(move || {
        let _ = sender.send(Event::Local(scan_local_library(&folders)));
    });
    if !prefs.is_national_net {
        let sender = tx.clone();
        tokio::spawn(async move {
            let _ = sender.send(Event::Popular(
                youtube::fetch_youtube_popular_tracks().await,
            ));
        });
    }
    let app = Player {
        source: usize::from(prefs.is_national_net),
        prefs,
        store,
        proxy,
        tx,
        rx,
        media: None,
        stream: None,
        sink: None,
        pb: PlaybackState::default(),
        volume: 0.72,
        generation: 0,
        loading: false,
        lyrics: None,
        lyrics_open: false,
        library: vec![],
        popular: providers::verified_iran_tracks(),
        results: vec![],
        query: String::new(),
        search_id: 0,
        searching: false,
        suggestions_open: false,
        suggestion_index: 0,
        search_task: None,
        sound_task: None,
        page: Page::Home,
        collapsed: false,
        offset: 0,
        pictures: HashMap::new(),
        pending: HashSet::new(),
        entry: String::new(),
        selected: None,
        track_menu: None,
        rotation: 0.,
        trail: vec![],
    };
    let result = run(
        Options {
            title: "Sepotify".into(),
            size: (1450., 880.),
            min_size: (1080., 700.),
            ..Default::default()
        },
        app,
    );
    drop(_enter);
    runtime.shutdown_background();
    result
}

async fn audio(track: Track, proxy: Arc<LocalAudioProxy>) -> Result<Audio, String> {
    if track.collection == "Device" {
        let file = std::fs::File::open(track.url).map_err(|e| e.to_string())?;
        return Ok(Box::new(
            Decoder::try_from(file).map_err(|e| e.to_string())?,
        ));
    }
    for refresh in [false, true] {
        if refresh {
            proxy.invalidate_cache_key(&track.id).await;
        }
        let resolved = providers::resolve_track_audio(&track, refresh).await;
        if !resolved.url.starts_with("https://") && !resolved.url.starts_with("http://") {
            continue;
        }
        let url = proxy.proxied_url_with_key(&resolved.url, &resolved.id);
        let Ok(res) = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(90))
            .build()
            .map_err(|e| e.to_string())?
            .get(url)
            .send()
            .await
        else {
            continue;
        };
        if !res.status().is_success() {
            continue;
        }
        let Ok(bytes) = res.bytes().await else {
            continue;
        };
        if let Ok(decoder) = Decoder::try_from(Cursor::new(bytes)) {
            return Ok(Box::new(decoder));
        }
    }
    Err("Could not load audio".into())
}
impl Player {
    fn save(&self, c: &mut Context) {
        if let Err(e) = self.store.save(&self.prefs) {
            c.toast(Some(Icon::Warning), e.to_string());
        }
    }
    fn catalog(&self) -> Vec<Track> {
        let mut seen = HashSet::new();
        self.prefs
            .recent_played_tracks_json
            .iter()
            .chain(&self.library)
            .chain(&self.popular)
            .chain(self.prefs.playlists_tracks_map_json.values().flatten())
            .filter(|t| seen.insert(&t.id))
            .cloned()
            .collect()
    }
    fn search(&mut self) {
        if let Some(task) = self.search_task.take() {
            task.abort();
        }
        self.search_id += 1;
        self.results.clear();
        self.searching = !self.query.trim().is_empty();
        if !self.searching {
            return;
        }
        let q = self.query.trim().to_owned();
        let id = self.search_id;
        if self.source == 2 {
            let term = q.to_lowercase();
            self.results = self
                .library
                .iter()
                .filter(|t| {
                    format!("{} {} {}", t.title, t.artist, t.album)
                        .to_lowercase()
                        .contains(&term)
                })
                .cloned()
                .collect();
            self.searching = false;
            return;
        }
        let tx = self.tx.clone();
        let national = self.source == 1;
        self.search_task = Some(tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(330)).await;
            let _ = tx.send(Event::Search(id, providers::search(&q, national).await));
        }));
    }
    fn navigate(&mut self, page: Page) {
        let preserve = matches!(
            (&self.page, &page),
            (Page::Explore, Page::Focus) | (Page::Focus, Page::Explore)
        );
        self.page = page;
        self.offset = 0;
        self.entry.clear();
        self.lyrics_open = false;
        self.query.clear();
        if !preserve {
            self.search();
        }
    }
    fn play(&mut self, t: Track, list: Vec<Track>) {
        self.pb.set_queue_and_select(t, list);
        self.load();
    }
    fn load(&mut self) {
        let Some(t) = self.pb.current_track().cloned() else {
            return;
        };
        self.generation += 1;
        self.sink = None;
        self.loading = true;
        self.pb.is_playing = true;
        self.lyrics = None;
        let id = self.generation;
        let tx = self.tx.clone();
        let proxy = self.proxy.clone();
        let song = t.clone();
        if let Some(task) = self.sound_task.take() {
            task.abort();
        }
        self.sound_task = Some(tokio::spawn(async move {
            let _ = tx.send(Event::Sound(id, audio(song, proxy).await));
        }));
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let _ = tx.send(Event::Lyrics(
                id,
                get_lyrics(&t.artist, &t.title, t.duration).await,
            ));
        });
    }
    fn skip(&mut self, next: bool) {
        if let Some(i) = if next {
            self.pb.next_index()
        } else {
            self.pb.prev_index()
        } {
            self.pb.current_index = Some(i);
            self.load();
        } else {
            self.pause(true);
        }
    }
    fn pause(&mut self, paused: bool) {
        self.pb.is_playing = !paused;
        if let Some(s) = &self.sink {
            if paused {
                s.pause()
            } else {
                s.play()
            }
        }
        if let Some(m) = &mut self.media {
            let _ = m.set_playback(if paused {
                MediaPlayback::Paused { progress: None }
            } else {
                MediaPlayback::Playing { progress: None }
            });
        }
    }
    fn toggle(&mut self) {
        if self.loading || self.sink.as_ref().is_some_and(|s| !s.empty()) {
            self.pause(self.pb.is_playing);
        } else if self.pb.current_track().is_some() {
            self.load();
        } else {
            let list = if self.pb.queue.is_empty() {
                self.catalog()
            } else {
                self.pb.queue.clone()
            };
            if let Some(t) = list.first() {
                self.play(t.clone(), list)
            }
        }
    }
    fn position(&self) -> f32 {
        self.sink.as_ref().map_or(0., |s| s.get_pos().as_secs_f32())
    }
    fn receive(&mut self, c: &mut Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Popular(list) if !list.is_empty() => self.popular = list,
                Event::Local(list) => {
                    self.library = list;
                    if self.source == 2 {
                        self.search();
                    }
                }
                Event::Search(id, list) if id == self.search_id => {
                    self.results = list;
                    self.searching = false;
                }
                Event::Lyrics(id, lyrics) if id == self.generation => self.lyrics = lyrics,
                Event::Sound(id, result) if id == self.generation => {
                    self.loading = false;
                    if self.stream.is_none() {
                        self.stream = OutputStreamBuilder::open_default_stream().ok();
                    }
                    match (result, &self.stream) {
                        (Ok(src), Some(stream)) => {
                            let sink = Sink::connect_new(stream.mixer());
                            sink.set_volume(self.volume);
                            if !self.pb.is_playing {
                                sink.pause()
                            }
                            let track = &mut self.pb.queue[self.pb.current_index.unwrap()];
                            if let Some(d) = src.total_duration() {
                                track.duration = d.as_secs().max(1) as i32;
                            }
                            sink.append(src);
                            self.sink = Some(sink);
                            if let Some(m) = &mut self.media {
                                let _ = m.set_metadata(MediaMetadata {
                                    title: Some(&track.title),
                                    artist: Some(&track.artist),
                                    album: Some(&track.album),
                                    cover_url: track.cover_url.as_deref(),
                                    duration: Some(Duration::from_secs(
                                        track.duration.max(0) as u64
                                    )),
                                });
                            }
                            Storage::add_recent_track(&mut self.prefs, track.clone());
                            self.save(c);
                            self.pause(!self.pb.is_playing);
                        }
                        (result, _) => {
                            self.pause(true);
                            c.toast(
                                Some(Icon::Warning),
                                result.err().unwrap_or_else(|| "No audio output".into()),
                            );
                        }
                    }
                }
                Event::Picture(url, pixels) => {
                    if let Some(img) = pixels {
                        let color = image::imageops::resize(
                            &img,
                            1,
                            1,
                            image::imageops::FilterType::Triangle,
                        )
                        .get_pixel(0, 0)
                        .0;
                        if self.pictures.len() >= 100 {
                            let key = self.pictures.keys().next().unwrap().clone();
                            let (old, _) = self.pictures.remove(&key).unwrap();
                            c.remove_image(old);
                            self.pending.remove(&key);
                        }
                        self.pictures.insert(
                            url,
                            (
                                c.add_image(img.width(), img.height(), img.into_raw()),
                                Color::hex(u32::from_be_bytes([0, color[0], color[1], color[2]])),
                            ),
                        );
                    }
                }
                Event::Key(key) => match key {
                    MediaKey::Play if !self.pb.is_playing => self.toggle(),
                    MediaKey::Pause => self.pause(true),
                    MediaKey::Toggle => self.toggle(),
                    MediaKey::Next => self.skip(true),
                    MediaKey::Previous => self.skip(false),
                    _ => {}
                },
                _ => {}
            }
        }
        if self.pb.is_playing && self.sink.as_ref().is_some_and(Sink::empty) {
            self.skip(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn decode_local_track_without_output_or_network() {
        // One second of mono silence at 8 kHz.
        let mut wav = b"RIFF".to_vec();
        wav.extend(16036_u32.to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(8000_u32.to_le_bytes());
        wav.extend(16000_u32.to_le_bytes());
        wav.extend([2, 0, 16, 0]);
        wav.extend(b"data");
        wav.extend(16000_u32.to_le_bytes());
        wav.resize(16044, 0);
        let file = std::env::temp_dir().join(format!("sepotify-test-{}.wav", std::process::id()));
        std::fs::write(&file, wav).unwrap();
        let mut track = providers::verified_iran_tracks().remove(0);
        track.collection = "Device".into();
        track.url = file.to_string_lossy().into_owned();
        let proxy = Arc::new(LocalAudioProxy::start().await.unwrap());
        let result = audio(track, proxy).await;
        std::fs::remove_file(file).unwrap();
        let mut src = result.unwrap();
        assert_eq!(src.total_duration(), Some(Duration::from_secs(1)));
        assert_eq!(src.next(), Some(0.));
    }
}
