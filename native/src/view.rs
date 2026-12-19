use super::*;
use rust_glass::input::Key;
const RED: Color = Color::hex(0xc30d40);
const WHITE: Color = Color::white(1.);
struct View<'a> {
    c: &'a mut Context,
    layer: usize,
    ink: Color,
    muted: Color,
    panel: Color,
    active: Color,
    room: Color,
    fa: bool,
}
impl View<'_> {
    fn tr(&self, en: &'static str, fa: &'static str) -> &'static str {
        if self.fa {
            fa
        } else {
            en
        }
    }
    fn paint(&mut self) -> rust_glass::Painter<'_> {
        self.c.painter(self.layer, self.c.screen)
    }
    fn box_at(&mut self, r: Rect, radius: f32, color: Color) {
        self.paint().fill(r, radius, color);
    }
    fn label(&mut self, r: Rect, s: &str, size: f32, color: Color, bold: bool) {
        let style = TextStyle::new(size).weight(if bold {
            Weight::Semibold
        } else {
            Weight::Regular
        });
        let layout = self.c.text.layout(s, &style);
        let x = if providers::is_persian_text(s) {
            (r.right() - layout.size.x).max(r.left())
        } else {
            r.left()
        };
        self.c.painter(self.layer, r).text(
            vec2(x, r.center().y - layout.size.y / 2.),
            &layout,
            color,
        );
    }
    fn center(&mut self, r: Rect, s: &str, size: f32, color: Color) {
        let layout = self
            .c
            .text
            .layout(s, &TextStyle::new(size).weight(Weight::Medium));
        self.c
            .painter(self.layer, r)
            .text_centered(r, &layout, color, 1.);
    }
    fn hit(&mut self, r: Rect, name: &str) -> Response {
        let id = Id::new((self.layer, name, r.left() as i32, r.top() as i32));
        self.c.focusable(id);
        let response = self
            .c
            .interact(id, r, self.c.screen, self.layer, Sense::Click);
        if self.c.shows_focus(id) {
            self.paint().stroke(r, 8., 1., RED);
        }
        response
    }
    fn button(&mut self, r: Rect, s: &str, primary: bool) -> bool {
        let response = self.hit(r, s);
        self.box_at(r, 10., if primary { RED } else { self.active });
        if response.hovered {
            self.box_at(r, 10., Color::white(0.09));
        }
        self.center(r, s, 14., if primary { WHITE } else { self.ink });
        response.clicked
    }
    fn icon(&mut self, r: Rect, icon: Icon, lit: bool) -> bool {
        let response = self.hit(r, icon.name());
        if response.hovered {
            self.box_at(r, 9., self.active);
        }
        let color = if lit { Color::hex(0xf34570) } else { self.ink };
        self.paint().icon(r.center(), 19., icon, color);
        response.clicked
    }
    fn glass(&mut self, r: Rect, radius: f32, amount: f32) {
        let mat = Material {
            refraction: amount,
            depth: radius,
            blur: 2.5,
            rim: 0.,
            dark_edge: 0.,
            inner_glow: 0.,
            shadow: 0.,
            ..Material::REGULAR
        };
        let mut glass = Glass::new(r, radius, mat.tinted(self.panel.alpha(0.52)));
        self.c
            .prepare_glass(Id::new(("glass", self.layer)), &mut glass, false);
        self.paint().glass(&glass);
    }
    fn slider(&mut self, r: Rect, value: f32) -> Option<f32> {
        let id = Id::new(("slider", r.left() as i32));
        let response = self
            .c
            .interact(id, r, self.c.screen, self.layer, Sense::Drag);
        let y = r.center().y;
        let x = r.left() + value.clamp(0., 1.) * r.width();
        self.box_at(
            rect(r.left(), y - 2., r.width(), 4.),
            2.,
            self.muted.alpha(0.35),
        );
        self.box_at(rect(r.left(), y - 2., x - r.left(), 4.), 2., self.ink);
        self.box_at(rect(x - 5., y - 5., 10., 10.), 5., self.ink);
        if response.held || response.released {
            Some(((self.c.pointer_or(r.center()).x - r.left()) / r.width()).clamp(0., 1.))
        } else {
            None
        }
    }
}
fn clock(seconds: f32) -> String {
    let s = seconds as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

impl App for Player {
    fn setup(&mut self, c: &mut Context) {
        c.text
            .add_font(include_bytes!("../../prototype/assets/vazirmatn.ttf").to_vec());
        c.text
            .add_font(include_bytes!("../../prototype/assets/ubuntu-regular.ttf").to_vec());
        c.text
            .add_font(include_bytes!("../../prototype/assets/ubuntu-medium.ttf").to_vec());
        c.text.sans = "Ubuntu".into();
    }
    #[cfg(windows)]
    fn window_created(&mut self, window: &rust_glass::winit::window::Window) {
        use rust_glass::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = window.window_handle() else {
            return;
        };
        if let RawWindowHandle::Win32(win) = handle.as_raw() {
            let cfg = souvlaki::PlatformConfig {
                dbus_name: "sepotify",
                display_name: "Sepotify",
                hwnd: Some(win.hwnd.get() as *mut _),
            };
            if let Ok(mut media) = MediaControls::new(cfg) {
                let tx = self.tx.clone();
                if media
                    .attach(move |e| {
                        let _ = tx.send(Event::Key(e));
                    })
                    .is_ok()
                {
                    self.media = Some(media);
                }
            }
        }
    }
    fn update(&mut self, c: &mut Context, _: &FrameInfo) {
        self.receive(c);
        c.request_repaint_after(Duration::from_millis(150));
        let dark = self.prefs.is_dark_theme;
        c.theme.dark = dark;
        c.theme.accent = RED;
        let color = |night, day| Color::hex(if dark { night } else { day });
        let layer = c.layer(Id::new("content"), Order::Content);
        let mut v = View {
            c,
            layer,
            ink: color(0xf3f4f8, 0x20212b),
            muted: color(0xb6b9c9, 0x575c70),
            room: color(0x101117, 0xf1f1f5),
            panel: color(0x191a22, 0xfafafd),
            active: color(0x292a36, 0xe3e3ed),
            fa: self.prefs.app_language == "fa",
        };
        self.draw(&mut v);
    }
}
impl Player {
    fn cover(&mut self, v: &mut View, r: Rect, t: &Track, radius: f32) {
        let mut image = None;
        if let Some(url) = &t.cover_url {
            if let Some((id, _)) = self.pictures.get(url) {
                image = Some(*id)
            } else if self.pending.insert(url.clone()) {
                let url = url.clone();
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let picture = async {
                        let bytes = shared_client()
                            .get(&url)
                            .send()
                            .await
                            .ok()?
                            .error_for_status()
                            .ok()?
                            .bytes()
                            .await
                            .ok()?;
                        tokio::task::spawn_blocking(move || {
                            image::load_from_memory(&bytes).ok().map(|img| {
                                img.resize_to_fill(480, 480, image::imageops::FilterType::Triangle)
                                    .into_rgba8()
                            })
                        })
                        .await
                        .ok()
                        .flatten()
                    }
                    .await;
                    let _ = tx.send(Event::Picture(url, picture));
                });
            }
        }
        if let Some(id) = image {
            v.paint().image(r, radius, id, rect(0., 0., 1., 1.), WHITE);
        } else {
            let color =
                Color::hex(t.gradient_colors.first().copied().unwrap_or(0x613658) & 0xffffff);
            v.paint()
                .gradient(r, radius, color, Color::hex(0x242637), vec2(1., 1.));
            v.paint()
                .icon(r.center(), r.width() * 0.43, Icon::Music, WHITE);
        }
    }
    fn draw(&mut self, v: &mut View) {
        let screen = v.c.screen;
        let w = screen.width();
        let h = screen.height();
        let catalog = self.catalog();
        let Some(now) = self
            .pb
            .current_track()
            .cloned()
            .or_else(|| self.pb.queue.first().cloned())
            .or_else(|| catalog.first().cloned())
        else {
            return;
        };
        let tone = now
            .cover_url
            .as_ref()
            .and_then(|u| self.pictures.get(u))
            .map_or(Color::hex(0x462e46), |p| p.1);
        v.c.background().gradient(
            screen.expand(64.),
            0.,
            v.room,
            v.room.lerp(tone, 0.20),
            vec2(1., 0.6),
        );
        if v.c.input.key(Key::Escape) {
            if !self.query.is_empty() {
                self.query.clear();
                self.search();
            } else if self.page == Page::Focus {
                self.navigate(Page::Explore)
            } else {
                self.navigate(Page::Home)
            }
        }
        if self.page == Page::Login {
            self.login(v);
            return;
        }
        let focus = self.page == Page::Focus;
        let side =
            v.c.animate_bool(Id::new("sidebar"), !self.collapsed && !focus, Tuning::SNAP)
                .clamp(0., 1.)
                * 208.;
        if side > 1. {
            self.sidebar(v, side, h);
        }
        let x = side + 24.;
        let width = w - x - 24.;
        let area = rect(x, 78., width, h - 186.);
        if focus {
            self.record(v, rect(x, 20., width, h - 130.), &now, true);
        } else {
            self.header(v, x, w);
            match self.page.clone() {
                Page::Home => self.home(v, area, &catalog),
                Page::Explore => self.explore(v, area, &now, &catalog),
                Page::Settings | Page::Add | Page::NewList => self.settings(v, area, &now),
                page => self.library_page(v, area, page, &catalog),
            }
        }
        v.layer = v.c.layer(Id::new("transport"), Order::Bar);
        self.transport(v, rect(x, h - 94., width, 76.), &now);
        if let Some((track, anchor)) = self.track_menu.clone() {
            v.layer = v.c.layer(Id::new("track-menu"), Order::Popup);
            let r = rect(
                anchor.x.min(w - 230.).max(0.),
                anchor.y.min(h - 180.),
                220.,
                162.,
            );
            v.c.interact(
                Id::new("menu-surface"),
                r,
                v.c.screen,
                v.layer,
                Sense::Hover,
            );
            v.paint().shadow(r, 12., 16., Color::black(0.3));
            v.box_at(r, 12., v.panel);
            for (i, label) in [
                v.tr("Play", "پخش"),
                v.tr("Add to queue", "افزودن به صف"),
                v.tr("Playlist and more", "پلی‌لیست و گزینه‌های بیشتر"),
            ]
            .iter()
            .enumerate()
            {
                let item = rect(
                    r.left() + 6.,
                    r.top() + 6. + i as f32 * 50.,
                    r.width() - 12.,
                    46.,
                );
                let hit = v.hit(item, label);
                if hit.hovered {
                    v.box_at(item, 8., v.active);
                }
                v.label(item.shrink(10.), label, 15., v.ink, false);
                if hit.clicked {
                    match i {
                        0 => self.play(track.clone(), vec![track.clone()]),
                        1 => self.pb.queue.push(track.clone()),
                        _ => {
                            self.selected = Some(track.clone());
                            self.navigate(Page::Add);
                        }
                    }
                    self.track_menu = None;
                }
            }
            if v.c.input.key(Key::Escape)
                || (v.c.input.pressed && !r.contains(v.c.pointer_or(vec2(0., 0.))))
            {
                self.track_menu = None;
            }
        }
    }
    fn sidebar(&mut self, v: &mut View, right: f32, h: f32) {
        let x = right - 208.;
        v.glass(rect(x, 0., 208., h), 0., 3.);
        v.paint().icon(vec2(x + 29., 33.), 22., Icon::Music, RED);
        v.label(rect(x + 46., 10., 118., 44.), "sepotify.", 23., v.ink, true);
        if v.icon(rect(x + 166., 15., 32., 36.), Icon::ChevronLeft, false) {
            self.collapsed = true;
        }
        let pages = [
            (Page::Home, Icon::Home, "Home", "خانه"),
            (Page::Explore, Icon::Search, "Explore", "کشف موسیقی"),
            (Page::Library, Icon::Grid, "Library", "کتابخانه"),
            (Page::Artists, Icon::User, "Artists", "هنرمندان"),
            (Page::Likes, Icon::Heart, "Liked songs", "پسندیده‌ها"),
        ];
        for (i, (page, icon, en, fa)) in pages.into_iter().enumerate() {
            let r = rect(x + 12., 72. + i as f32 * 46., 184., 40.);
            let action = v.hit(r, en);
            if self.page == page || action.hovered {
                v.box_at(r, 9., v.active);
            }
            let ink = v.ink;
            v.paint().icon(vec2(x + 34., r.center().y), 19., icon, ink);
            v.label(
                rect(x + 55., r.top(), 125., 40.),
                v.tr(en, fa),
                15.,
                ink,
                self.page == page,
            );
            if action.clicked {
                self.navigate(page);
            }
        }
        v.label(
            rect(x + 20., 323., 130., 35.),
            v.tr("Playlists", "پلی‌لیست‌ها"),
            15.,
            v.ink,
            true,
        );
        if v.icon(rect(x + 158., 323., 34., 34.), Icon::Plus, false) {
            self.navigate(Page::NewList);
        }
        let mut names: Vec<_> = self
            .prefs
            .playlists_tracks_map_json
            .keys()
            .cloned()
            .collect();
        names.sort();
        for (i, name) in names
            .into_iter()
            .take(((h - 480.) / 42.) as usize)
            .enumerate()
        {
            if v.button(
                rect(x + 14., 370. + i as f32 * 42., 180., 36.),
                &name,
                false,
            ) {
                self.navigate(Page::Playlist(name));
            }
        }
        if v.button(
            rect(x + 14., h - 104., 180., 38.),
            v.tr("Guest · Sign in", "ورود به حساب"),
            false,
        ) {
            self.navigate(Page::Login);
        }
        if v.button(
            rect(x + 14., h - 56., 180., 38.),
            v.tr("Settings", "تنظیمات"),
            false,
        ) {
            self.navigate(Page::Settings);
        }
    }
    fn header(&mut self, v: &mut View, mut x: f32, w: f32) {
        if self.collapsed {
            if v.icon(rect(x, 16., 36., 38.), Icon::ChevronRight, false) {
                self.collapsed = false;
            }
            x += 44.;
        }
        let width = ((w - x - 145.) * 0.52).clamp(240., 520.);
        let r = rect(x, 16., width, 44.);
        let hint = v.tr(
            "Search songs, artists, albums…",
            "جست‌وجوی آهنگ، هنرمند، آلبوم…",
        );
        let response = region(v.c, "search", r, |ui| {
            ui.add(
                TextEdit::new(&mut self.query)
                    .search()
                    .hint(hint)
                    .width(width),
            )
        });
        if response.changed {
            self.search();
            self.suggestions_open = true;
            self.suggestion_index = 0;
        }
        if response.clicked && !self.query.trim().is_empty() {
            self.suggestions_open = true;
        }
        if v.c.input.modifiers.ctrl && v.c.input.key(Key::Char('k')) {
            v.c.set_focus(Some(response.id));
            self.suggestions_open = true;
        }
        let source = match self.source {
            1 => v.tr("National", "ملی"),
            2 => v.tr("Local", "محلی"),
            _ => v.tr("Online", "آنلاین"),
        };
        if v.button(rect(x + width + 12., 19., 90., 36.), source, false) {
            self.source = (self.source + 1) % 3;
            self.prefs.is_national_net = self.source == 1;
            self.save(v.c);
            self.search();
            self.suggestions_open = true;
        }
        if v.icon(
            rect(w - 112., 16., 38., 38.),
            if self.prefs.is_dark_theme {
                Icon::Sun
            } else {
                Icon::Moon
            },
            false,
        ) {
            self.prefs.is_dark_theme = !self.prefs.is_dark_theme;
            self.save(v.c);
        }
        if v.icon(rect(w - 63., 16., 38., 38.), Icon::User, false) {
            self.navigate(Page::Login);
        }
        if self.query.trim().is_empty() || !self.suggestions_open {
            return;
        }
        let old = v.layer;
        v.layer = v.c.layer(Id::new("suggestions"), Order::Popup);
        let list = self.results.clone();
        let count = list
            .len()
            .min(7)
            .min(((v.c.screen.height() - 140.) / 64.) as usize);
        let panel = rect(
            x,
            66.,
            width,
            if count == 0 {
                65.
            } else {
                18. + count as f32 * 64.
            },
        );
        v.c.interact(
            Id::new("dropdown"),
            panel,
            v.c.screen,
            v.layer,
            Sense::Hover,
        );
        v.paint().shadow(panel, 12., 15., Color::black(0.25));
        v.box_at(panel, 12., v.panel);
        if count == 0 {
            v.label(
                panel.shrink(16.),
                if self.searching {
                    v.tr("Searching…", "در حال جست‌وجو…")
                } else {
                    v.tr("No matches", "نتیجه‌ای نیست")
                },
                15.,
                v.muted,
                false,
            );
        } else {
            self.suggestion_index = self.suggestion_index.min(count - 1);
            if v.c.input.key(Key::Down) {
                self.suggestion_index = (self.suggestion_index + 1) % count;
            }
            if v.c.input.key(Key::Up) {
                self.suggestion_index = (self.suggestion_index + count - 1) % count;
            }
            let mut chosen = None;
            for (i, t) in list.iter().take(count).enumerate() {
                let item = rect(x + 8., 74. + i as f32 * 64., width - 16., 60.);
                let hit = v.hit(item, "suggestion");
                if hit.hovered {
                    self.suggestion_index = i;
                }
                if self.suggestion_index == i {
                    v.box_at(item, 8., v.active);
                }
                self.cover(v, rect(item.left() + 8., item.top() + 8., 44., 44.), t, 7.);
                v.label(
                    rect(item.left() + 64., item.top() + 5., item.width() - 100., 26.),
                    &t.title,
                    16.,
                    v.ink,
                    true,
                );
                v.label(
                    rect(
                        item.left() + 64.,
                        item.top() + 31.,
                        item.width() - 100.,
                        23.,
                    ),
                    &t.artist,
                    14.,
                    v.muted,
                    false,
                );
                let muted = v.muted;
                v.paint().icon(
                    vec2(item.right() - 18., item.center().y),
                    16.,
                    Icon::Music,
                    muted,
                );
                if hit.clicked {
                    chosen = Some(i);
                }
            }
            if v.c.input.key(Key::Enter) {
                chosen = Some(self.suggestion_index);
            }
            if let Some(i) = chosen {
                Storage::add_recent_search(&mut self.prefs, &self.query);
                self.save(v.c);
                self.navigate(Page::Explore);
                self.results = list.clone();
                self.play(list[i].clone(), list.clone());
                self.suggestions_open = false;
            }
        }
        if v.c.input.pressed
            && !panel.contains(v.c.pointer_or(vec2(0., 0.)))
            && !r.contains(v.c.pointer_or(vec2(0., 0.)))
        {
            self.suggestions_open = false;
        }
        v.layer = old;
    }

    fn row(&mut self, v: &mut View, r: Rect, t: &Track, menu: bool) -> bool {
        let x = r.left();
        let y = r.center().y;
        let res = v.hit(
            rect(
                x,
                r.top(),
                r.width() - if menu { 40. } else { 0. },
                r.height(),
            ),
            &t.id,
        );
        if res.hovered || self.pb.current_track().is_some_and(|p| p.id == t.id) {
            v.box_at(r, 9., v.active);
        }
        self.cover(v, rect(x + 7., y - 19., 38., 38.), t, 6.);
        v.label(
            rect(x + 56., y - 22., r.width() - 100., 24.),
            &t.title,
            16.,
            v.ink,
            true,
        );
        v.label(
            rect(x + 56., y, r.width() - 100., 22.),
            &t.artist,
            14.,
            v.muted,
            false,
        );
        if menu {
            if v.icon(
                rect(r.right() - 39., y - 18., 36., 36.),
                Icon::Ellipsis,
                false,
            ) {
                self.track_menu = Some((t.clone(), vec2(r.right() - 220., r.bottom())));
            }
        } else {
            let col = v.muted;
            v.paint()
                .icon(vec2(r.right() - 20., y), 15., Icon::Play, col);
        }
        res.clicked
    }
    fn scroll(&mut self, v: &View, r: Rect, max: usize) {
        if v.c.input.pointer.is_some_and(|p| r.contains(p)) && self.query.is_empty() {
            let d = v.c.input.scroll.y;
            if d < 0. {
                self.offset += 1
            } else if d > 0. {
                self.offset = self.offset.saturating_sub(1)
            }
        }
        self.offset = self.offset.min(max);
    }
    fn home(&mut self, v: &mut View, a: Rect, list: &[Track]) {
        let Some(t) = list.first() else { return };
        let size = ((a.width() - 36.) / 2.)
            .min(520.)
            .min((a.height() - 50.).max(390.));
        let x = a.center().x - size - 18.;
        let y = a.top();
        let hero = rect(x, y, size, size);
        self.cover(v, hero, t, 14.);
        v.paint().gradient(
            hero,
            14.,
            Color::black(0.),
            Color::black(0.55),
            vec2(0., 1.),
        );
        v.label(
            rect(x + 20., hero.bottom() - 92., size - 104., 80.),
            &t.artist,
            size * 0.082,
            WHITE,
            true,
        );
        if v.button(
            rect(hero.right() - 78., hero.bottom() - 73., 60., 44.),
            v.tr("Play", "پخش"),
            true,
        ) {
            self.play(t.clone(), list.to_vec());
        }
        let x = hero.right() + 36.;
        v.box_at(rect(x, y, size, size), 14., v.panel);
        self.cover(v, rect(x + 17., y + 17., 52., 52.), t, 26.);
        v.label(
            rect(x + 82., y + 14., size - 105., 34.),
            &t.artist,
            23.,
            v.ink,
            true,
        );
        v.label(
            rect(x + 82., y + 47., size - 105., 24.),
            &t.album,
            15.,
            v.muted,
            false,
        );
        if v.button(
            rect(x + 16., y + 83., 135., 36.),
            v.tr("View artist", "نمایش هنرمند"),
            false,
        ) {
            self.navigate(Page::Artist(t.artist.clone()));
        }
        v.label(
            rect(x + 17., y + 129., size - 40., 34.),
            v.tr("Top songs", "آهنگ‌های برتر"),
            19.,
            v.ink,
            true,
        );
        let top: Vec<Track> = list
            .iter()
            .filter(|s| s.artist == t.artist)
            .cloned()
            .collect();
        for (i, s) in top.iter().take(((size - 172.) / 52.) as usize).enumerate() {
            if self.row(
                v,
                rect(x + 12., y + 166. + i as f32 * 52., size - 24., 51.),
                s,
                true,
            ) {
                self.play(s.clone(), list.to_vec());
            }
        }
        let y = hero.bottom() + 9.;
        if a.bottom() - y < 60. {
            return;
        }
        v.label(
            rect(a.left(), y, 180., 34.),
            v.tr("Albums", "آلبوم‌ها"),
            19.,
            v.ink,
            true,
        );
        if v.button(
            rect(a.right() - 90., y, 90., 31.),
            v.tr("View all", "نمایش همه"),
            false,
        ) {
            self.navigate(Page::Library);
        }
        let avail = a.bottom() - y - 42.;
        let cols = (a.width() / (avail + 15.)).ceil().clamp(5., 10.) as usize;
        let step = (a.width() + 15.) / cols as f32;
        let d = (step - 15.).min(avail);
        if d < 36. {
            return;
        }
        for (i, s) in list.iter().take(cols).enumerate() {
            let r = rect(a.left() + step * i as f32, y + 40., d, d);
            self.cover(v, r, s, 10.);
            if v.hit(r, "album").clicked {
                self.play(s.clone(), list.to_vec());
                self.navigate(Page::Explore);
            }
        }
    }
    fn library_page(&mut self, v: &mut View, a: Rect, page: Page, catalog: &[Track]) {
        let artists = page == Page::Artists;
        let mut y = a.top();
        let mut list = match &page {
            Page::Queue => self.pb.queue.clone(),
            Page::Playlist(n) => self
                .prefs
                .playlists_tracks_map_json
                .get(n)
                .cloned()
                .unwrap_or_default(),
            Page::Likes => catalog
                .iter()
                .filter(|t| self.prefs.liked_track_ids.contains(&t.id))
                .cloned()
                .collect(),
            Page::Artist(n) => self
                .results
                .iter()
                .chain(catalog)
                .filter(|t| t.artist == *n)
                .cloned()
                .collect(),
            _ if self.source == 2 => self.library.clone(),
            _ => catalog.to_vec(),
        };
        let mut seen = HashSet::new();
        if page != Page::Queue {
            list.retain(|t| {
                seen.insert(if artists {
                    t.artist.clone()
                } else {
                    t.id.clone()
                })
            });
        }
        let title = match &page {
            Page::Artist(n) | Page::Playlist(n) => n,
            Page::Queue => v.tr("Queue", "صف پخش"),
            Page::Likes => v.tr("Liked songs", "پسندیده‌ها"),
            Page::Artists => v.tr("Artists", "هنرمندان"),
            _ => v.tr("Library", "کتابخانه"),
        };
        let x = a.left();
        let w = a.width();
        if let (Page::Artist(_), Some(t)) = (&page, list.first()) {
            let d = (a.height() * 0.43).min(310.);
            v.box_at(rect(x, y, w, d), 16., Color::hex(0x08090c));
            self.cover(v, rect(a.right() - d, y, d, d), t, 14.);
            v.label(
                rect(x + 26., y + d - 123., w - d - 36., 80.),
                title,
                46.,
                WHITE,
                true,
            );
            if v.button(
                rect(x + 20., y + 16., 100., 36.),
                v.tr("Artists", "هنرمندان"),
                false,
            ) {
                self.navigate(Page::Artists);
            }
            y += d - 38.;
            v.box_at(rect(x, y, w, a.bottom() - y), 28., v.panel);
            v.label(
                rect(x + 23., y + 12., w - 50., 38.),
                v.tr("Top tracks", "آهنگ‌های برتر"),
                20.,
                v.ink,
                true,
            );
        } else {
            v.label(rect(x, y, w - 160., 42.), title, 27., v.ink, true);
            if let Page::Playlist(n) = &page {
                let confirm = self.entry == "delete";
                if v.button(
                    rect(a.right() - 150., y, 150., 38.),
                    if confirm {
                        v.tr("Confirm deletion", "تأیید حذف")
                    } else {
                        v.tr("Delete playlist", "حذف پلی‌لیست")
                    },
                    confirm,
                ) {
                    if confirm {
                        self.prefs.playlists_tracks_map_json.remove(n);
                        self.save(v.c);
                        self.navigate(Page::Library);
                    } else {
                        self.entry = "delete".into();
                    }
                }
            }
        }
        y += 56.;
        let count = ((a.bottom() - y) / 60.) as usize;
        self.scroll(v, a, list.len().saturating_sub(count));
        if list.is_empty() {
            v.center(a, v.tr("No tracks yet", "هنوز آهنگی نیست"), 18., v.muted);
        }
        for (i, t) in list.iter().skip(self.offset).take(count).enumerate() {
            let r = rect(x + 12., y + 60. * i as f32, w - 24., 58.);
            if artists {
                self.cover(v, rect(r.left() + 6., r.top() + 6., 46., 46.), t, 23.);
                v.label(
                    rect(r.left() + 68., r.top(), r.width() - 84., 58.),
                    &t.artist,
                    18.,
                    v.ink,
                    true,
                );
                if v.hit(r, "artist").clicked {
                    self.navigate(Page::Artist(t.artist.clone()));
                }
            } else if self.row(v, r, t, true) {
                self.play(t.clone(), list.clone());
            }
        }
    }
    fn explore(&mut self, v: &mut View, a: Rect, t: &Track, catalog: &[Track]) {
        let w = (a.width() * 0.30).clamp(290., 490.);
        let x = a.right() - w;
        let y = a.top();
        let d = (a.height() * 0.93).min(a.width() * 0.46).min(660.);
        let left = x - d * 0.56;
        let width = left - a.left() - 18.;
        let list = if !self.results.is_empty() {
            self.results.clone()
        } else if self.source == 2 {
            self.library.clone()
        } else {
            catalog.to_vec()
        };
        v.label(
            rect(a.left(), y, width, 40.),
            if self.results.is_empty() {
                v.tr("For you", "برای شما")
            } else {
                v.tr("Search results", "نتایج جست‌وجو")
            },
            20.,
            v.ink,
            true,
        );
        let count = ((a.height() - 50.) / 65.) as usize;
        let region = rect(a.left(), y, width, a.height());
        if !self.lyrics_open {
            self.scroll(v, region, list.len().saturating_sub(count));
        }
        for (i, s) in list
            .iter()
            .skip(if self.lyrics_open { 0 } else { self.offset })
            .take(count)
            .enumerate()
        {
            if self.row(
                v,
                rect(a.left(), y + 48. + i as f32 * 65., width, 61.),
                s,
                true,
            ) {
                self.play(s.clone(), list.clone());
            }
        }
        self.record(v, rect(left, a.center().y - d / 2., d, d), t, false);
        let card = rect(x, y, w, a.height());
        v.box_at(card, 14., v.panel);
        let inner = w - 36.;
        let x = x + 18.;
        if self.lyrics_open {
            if v.button(
                rect(x, y + 15., inner, 40.),
                v.tr("‹  Song details", "بازگشت به اطلاعات آهنگ"),
                false,
            ) {
                self.lyrics_open = false;
                self.offset = 0;
            }
            let mut lines = Vec::new();
            if let Some(lyrics) = &self.lyrics {
                let current = lyrics
                    .lines
                    .partition_point(|l| l.time_sec <= self.position());
                for (i, line) in lyrics.lines.iter().enumerate() {
                    lines.push((line.text.clone(), lyrics.is_synced && current == i + 1));
                }
                if lines.is_empty() {
                    lines.extend(
                        lyrics
                            .plain_lyrics
                            .as_deref()
                            .unwrap_or("")
                            .lines()
                            .map(|l| (l.to_string(), false)),
                    );
                }
            }
            let rows = ((a.height() - 75.) / 39.) as usize;
            self.scroll(v, card, lines.len().saturating_sub(rows));
            if lines.is_empty() {
                v.center(
                    card,
                    v.tr("Lyrics unavailable", "متن در دسترس نیست"),
                    17.,
                    v.muted,
                );
            }
            for (i, (s, on)) in lines.iter().skip(self.offset).take(rows).enumerate() {
                v.label(
                    rect(x, y + 67. + i as f32 * 39., inner, 39.),
                    s,
                    18.,
                    if *on { Color::hex(0xee4569) } else { v.ink },
                    *on,
                );
            }
            return;
        }
        let size = inner.min(a.height() - 236.);
        let cover = rect(x + (inner - size) * 0.5, y + 18., size, size);
        self.cover(v, cover, t, 10.);
        if v.hit(cover, "focus").clicked {
            self.navigate(Page::Focus);
        }
        let y = cover.bottom() + 9.;
        v.label(rect(x, y, inner, 38.), &t.title, 25., v.ink, true);
        let artist = rect(x, y + 38., inner, 30.);
        v.label(artist, &t.artist, 17., v.muted, false);
        if v.hit(artist, "artist").clicked {
            let data = list.clone();
            self.navigate(Page::Artist(t.artist.clone()));
            self.results = data;
        }
        for (i, (key, value)) in [
            (v.tr("Album", "آلبوم"), t.album.clone()),
            (v.tr("Duration", "مدت"), clock(t.duration as f32)),
            (v.tr("Source", "منبع"), t.collection.clone()),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + 76. + i as f32 * 25.;
            v.label(rect(x, top, 82., 25.), key, 15., v.muted, false);
            v.label(
                rect(x + 86., top, inner - 86., 25.),
                &value,
                15.,
                v.ink,
                false,
            );
        }
        let y = a.bottom() - 56.;
        let label = if self.loading {
            v.tr("Loading…", "در حال بارگیری")
        } else if self.pb.is_playing {
            v.tr("Pause", "مکث")
        } else {
            v.tr("Play", "پخش")
        };
        if v.button(rect(x, y, inner / 2. - 5., 40.), label, true) {
            self.toggle();
        }
        if v.button(
            rect(x + inner / 2. + 5., y, inner / 2. - 5., 40.),
            v.tr("Lyrics  ›", "متن آهنگ"),
            false,
        ) {
            self.lyrics_open = true;
            self.offset = 0;
        }
    }
    fn record(&mut self, v: &mut View, a: Rect, t: &Track, focus: bool) {
        let d = if focus {
            (a.height() - 140.).min(a.width() * 0.75)
        } else {
            a.width()
        };
        let center = a.center() - vec2(0., if focus { 40. } else { 0. });
        let x = center.x - d / 2.;
        let y = center.y - d / 2.;
        let disc = rect(x, y, d, d);
        if self.pb.is_playing && !self.loading {
            self.rotation += v.c.dt * 0.9;
            v.c.request_repaint();
        }
        v.paint().shadow(disc, d / 2., 24., Color::black(0.35));
        v.paint().gradient(
            disc,
            d / 2.,
            Color::hex(0x040505),
            Color::hex(0x222326),
            vec2(self.rotation.cos(), self.rotation.sin()),
        );
        for i in 0..48 {
            let radius = d * (0.16 + i as f32 * 0.007);
            v.paint().stroke(
                disc.shrink(d / 2. - radius),
                radius,
                0.7,
                Color::white(0.047),
            );
            for angle in [self.rotation, self.rotation + std::f32::consts::PI] {
                v.paint().arc(
                    center,
                    radius,
                    d * 0.007,
                    angle,
                    0.64,
                    Color::white(0.),
                    Color::white(0.084),
                );
                v.paint().arc(
                    center,
                    radius,
                    d * 0.007,
                    angle + 0.64,
                    0.64,
                    Color::white(0.084),
                    Color::white(0.),
                );
            }
        }
        self.cover(v, disc.shrink(d * 0.35), t, d * 0.15);
        v.box_at(rect(center.x - 4., center.y - 4., 8., 8.), 4., WHITE);
        let base = vec2(x + d * 0.51, y + d * 0.05);
        let p = self.position() / t.duration.max(1) as f32;
        let angle = if self.pb.is_playing {
            0.89 - p * 0.5
        } else {
            1.42
        };
        let dir = vec2(-angle.sin(), angle.cos());
        let tip = base + dir * d * 0.35;
        v.paint().line(base, tip, 7., Color::hex(0x494950));
        v.paint().line(base, tip, 3., Color::hex(0xd0d0da));
        v.paint()
            .line(tip - dir * d * 0.056, tip, 13., Color::hex(0x404044));
        v.box_at(
            rect(base.x - 10., base.y - 10., 20., 20.),
            10.,
            Color::hex(0x858691),
        );
        let r = rect(x, y, if focus { d } else { d * 0.56 }, d);
        let action = v.hit(r, "vinyl");
        let caption = v.tr("Focus on the music", "تمرکز روی موسیقی");
        if !focus
            && action.hovered
            && v.c
                .input
                .pointer
                .is_some_and(|p| (p - center).length() <= d * 0.5)
        {
            tooltip(v.c, action.id, r, caption);
        }
        if action.clicked {
            self.navigate(if focus { Page::Explore } else { Page::Focus });
        }
        if focus {
            if v.icon(rect(a.left(), a.top(), 40., 40.), Icon::ChevronLeft, false) {
                self.navigate(Page::Explore);
            }
            let line = self.lyrics.as_ref().filter(|l| l.is_synced).and_then(|l| {
                l.lines
                    .iter()
                    .rev()
                    .find(|line| line.time_sec <= self.position())
            });
            let dy = line.map_or(0., |l| {
                10. * (1. - (self.position() - l.time_sec) * 3.).max(0.)
            });
            v.center(
                rect(a.left(), disc.bottom() + 20. + dy, a.width(), 54.),
                line.map_or(t.title.as_str(), |l| l.text.as_str()),
                28.,
                v.ink,
            );
            v.center(
                rect(a.left(), disc.bottom() + 74., a.width(), 28.),
                &t.artist,
                16.,
                v.muted,
            );
        }
    }
    fn transport(&mut self, v: &mut View, r: Rect, t: &Track) {
        v.glass(r, 38., 10.);
        let x = r.left() + 19.;
        let y = r.center().y;
        let end = r.right() - 18.;
        let art = rect(x, y - 22., 44., 44.);
        self.cover(v, art, t, 22.);
        if v.hit(art, "track").clicked {
            self.navigate(Page::Explore);
        }
        v.label(
            rect(x + 54., y - 23., 117., 24.),
            &t.title,
            14.,
            v.ink,
            true,
        );
        v.label(rect(x + 54., y, 117., 22.), &t.artist, 13., v.muted, false);
        let btn = |at| rect(at, y - 18., 35., 36.);
        if v.icon(
            btn(x + 171.),
            Icon::Heart,
            self.prefs.liked_track_ids.contains(&t.id),
        ) {
            Storage::toggle_like(&mut self.prefs, &t.id);
            self.save(v.c);
        }
        if v.icon(btn(x + 210.), Icon::Backward, false) {
            self.skip(false);
        }
        let play = btn(x + 250.);
        let res = v.hit(play, "play");
        v.box_at(play, 18., v.ink);
        let room = v.room;
        v.paint().icon(
            play.center(),
            18.,
            if self.loading {
                Icon::Ellipsis
            } else if self.pb.is_playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            room,
        );
        if res.clicked {
            self.toggle();
        }
        if v.icon(btn(x + 290.), Icon::Forward, false) {
            self.skip(true);
        }
        let pos = self.position();
        let duration = t.duration.max(1) as f32;
        v.center(rect(x + 330., y - 15., 47., 30.), &clock(pos), 12., v.ink);
        if let Some(f) = v.slider(rect(x + 382., y - 14., end - x - 660., 28.), pos / duration) {
            if let Some(s) = &self.sink {
                let _ = s.try_seek(Duration::from_secs_f32(f * duration));
            }
        }
        v.center(
            rect(end - 274., y - 15., 48., 30.),
            &clock(duration),
            12.,
            v.ink,
        );
        let ink = v.ink;
        v.paint().icon(vec2(end - 211., y), 17., Icon::Volume, ink);
        if let Some(f) = v.slider(rect(end - 193., y - 14., 75., 28.), self.volume) {
            self.volume = f;
            if let Some(s) = &self.sink {
                s.set_volume(f);
            }
        }
        if v.button(btn(end - 109.), "⤨", self.pb.is_shuffle) {
            let playing = self.pb.is_playing;
            self.pb.toggle_shuffle();
            if let Some(t) = self.pb.current_track().cloned() {
                self.pb.set_queue_and_select(t, self.pb.queue.clone());
                self.pb.is_playing = playing;
            }
        }
        if v.button(
            btn(end - 72.),
            if self.pb.repeat_mode == RepeatMode::One {
                "1"
            } else {
                "↻"
            },
            self.pb.repeat_mode != RepeatMode::Off,
        ) {
            self.pb.cycle_repeat();
        }
        if v.icon(btn(end - 35.), Icon::Layers, self.page == Page::Queue) {
            self.navigate(Page::Queue);
        }
    }
    fn settings(&mut self, v: &mut View, a: Rect, now: &Track) {
        let x = a.center().x - 205.;
        let y = a.top() + 42.;
        v.box_at(rect(x - 22., y - 22., 454., a.height() - 50.), 20., v.panel);
        let row = |i: f32| rect(x, y + i * 54., 410., 42.);
        if self.page == Page::NewList {
            v.label(
                row(0.),
                v.tr("New playlist", "پلی‌لیست جدید"),
                23.,
                v.ink,
                true,
            );
            region(v.c, "list", row(1.), |ui| {
                ui.add(TextEdit::new(&mut self.entry).width(410.))
            });
            if v.button(row(2.), v.tr("Create", "ساخت"), true) && !self.entry.trim().is_empty()
            {
                let n = self.entry.trim().to_owned();
                self.prefs
                    .playlists_tracks_map_json
                    .entry(n.clone())
                    .or_default();
                self.save(v.c);
                self.navigate(Page::Playlist(n));
            }
        } else if self.page == Page::Add {
            let t = self.selected.clone().unwrap_or_else(|| now.clone());
            v.label(row(0.), &t.title, 22., v.ink, true);
            if v.button(row(1.), v.tr("Add to queue", "افزودن به صف"), false) {
                self.pb.queue.push(t.clone());
                self.navigate(Page::Queue);
            }
            if v.button(
                row(2.),
                v.tr("Like / unlike", "تغییر وضعیت پسند"),
                self.prefs.liked_track_ids.contains(&t.id),
            ) {
                Storage::toggle_like(&mut self.prefs, &t.id);
                self.save(v.c);
            }
            if v.button(
                row(3.),
                v.tr("Mark for download", "علامت‌گذاری برای دانلود"),
                self.prefs.downloaded_track_ids.contains(&t.id),
            ) {
                Storage::toggle_download(&mut self.prefs, &t.id);
                self.save(v.c);
            }
            v.label(
                row(4.),
                v.tr("Add to playlist", "افزودن به پلی‌لیست"),
                16.,
                v.muted,
                true,
            );
            let mut names: Vec<_> = self
                .prefs
                .playlists_tracks_map_json
                .keys()
                .cloned()
                .collect();
            names.sort();
            let count = ((a.height() - 364.) / 54.) as usize;
            self.scroll(v, a, names.len().saturating_sub(count));
            for (i, n) in names.into_iter().skip(self.offset).take(count).enumerate() {
                if v.button(row(5. + i as f32), &n, false) {
                    let list = self
                        .prefs
                        .playlists_tracks_map_json
                        .entry(n.clone())
                        .or_default();
                    if !list.iter().any(|s| s.id == t.id) {
                        list.push(t.clone());
                        self.save(v.c);
                    }
                    self.navigate(Page::Playlist(n));
                }
            }
        } else {
            v.label(row(0.), v.tr("Settings", "تنظیمات"), 24., v.ink, true);
            if v.button(
                row(1.),
                v.tr("Light appearance", "حالت روشن"),
                !self.prefs.is_dark_theme,
            ) {
                self.prefs.is_dark_theme = !self.prefs.is_dark_theme;
                self.save(v.c);
            }
            if v.button(row(2.), v.tr("فارسی", "English"), false) {
                self.prefs.app_language = if v.fa { "en" } else { "fa" }.into();
                self.save(v.c);
            }
            for (i, s) in [
                v.tr("Online", "آنلاین"),
                v.tr("National", "ملی"),
                v.tr("Local", "محلی"),
            ]
            .iter()
            .enumerate()
            {
                if v.button(row(4. + i as f32), s, self.source == i) {
                    self.source = i;
                    self.prefs.is_national_net = i == 1;
                    self.save(v.c);
                }
            }
        }
    }
    fn login(&mut self, v: &mut View) {
        let a = v.c.screen;
        let time = v.c.time;
        if let Some(p) = v.c.input.pointer {
            if self
                .trail
                .last()
                .is_none_or(|(q, _)| (*q - p).length() > 20.)
            {
                self.trail.push((p, time));
            }
        }
        self.trail.retain(|(_, t)| time - t < 0.5);
        for (p, t) in &self.trail {
            let f = 1. - ((time - t) * 2.) as f32;
            let ink = v.ink.alpha(f * 0.6);
            v.paint().icon(
                *p,
                12. + f * 16.,
                [Icon::Music, Icon::Volume, Icon::Play][(*t * 10.) as usize % 3],
                ink,
            );
            v.c.request_repaint();
        }
        v.label(
            rect(60., a.center().y - 70., a.width() / 2., 110.),
            "sepotify.",
            64.,
            v.ink,
            true,
        );
        let x = a.width() * 0.72 - 180.;
        let y = a.center().y - 130.;
        v.glass(rect(x - 32., y - 32., 424., 324.), 26., 10.);
        let row = |i: f32| rect(x, y + i * 56., 360., 44.);
        v.label(
            row(0.),
            v.tr("Sign in preview", "پیش‌نمایش ورود"),
            24.,
            v.ink,
            true,
        );
        if self.offset == 0 {
            region(v.c, "email", row(1.), |ui| {
                ui.add(
                    TextEdit::new(&mut self.entry)
                        .hint("you@example.com")
                        .width(360.),
                )
            });
            if v.button(row(2.), v.tr("Continue with email", "ادامه با ایمیل"), true)
                && self.entry.contains('@')
            {
                self.offset = 1;
            }
        } else {
            v.center(
                row(1.),
                v.tr(
                    "Inbox preview · No email sent",
                    "پیش‌نمایش صندوق ورودی · ایمیلی ارسال نشد",
                ),
                15.,
                v.ink,
            );
            if v.button(row(2.), v.tr("Change email", "تغییر ایمیل"), false) {
                self.offset = 0;
            }
        }
        if v.button(
            row(3.),
            v.tr("Continue as guest", "ادامه به‌عنوان مهمان"),
            false,
        ) {
            self.navigate(Page::Home);
        }
    }
}
