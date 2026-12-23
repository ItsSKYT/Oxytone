//! Window frame: navigation rail, content sheet with its top bar, deck or bar, login and lyrics.

use super::*;
use crate::i18n::{tr, trf};

const RAIL_W: f32 = 72.;
const GAP: f32 = 10.;

impl Oxytone {
    /// Average colour of the playing cover, from whichever size is already decoded.
    fn playing_color(&self) -> Option<Hsla> {
        let thumb = self.playback.track.as_ref()?.image.clone()?;
        let big = deck::big_cover(&Some(thumb.clone()))?;
        let keys = [format!("300|{big}"), format!("96|{thumb}")];
        let img = keys
            .iter()
            .find_map(|k| match self.images.get(k.as_str()) {
                Some(ImgState::Ready(i, _)) => Some(i),
                _ => None,
            })?;
        avg_color(img.as_bytes(0)?)
    }

    /// New bar heights for the Sound page. False = nothing moved.
    pub(super) fn update_levels(&mut self) -> bool {
        let before = self.levels;
        if !self.playback.playing {
            self.levels
                .iter_mut()
                .for_each(|l| *l = if *l < 0.004 { 0. } else { *l * 0.85 });
        } else if crate::platform::demo() {
            let t = self.pb_at.elapsed().as_secs_f32();
            for (i, l) in self.levels.iter_mut().enumerate() {
                let x = i as f32 / pages::LEVELS as f32;
                let beat = (1. - (t * 2.1).fract()) * (1. - x).powi(3);
                *l = (0.25
                    + 0.2 * (t * 3. + i as f32 * 0.7).sin()
                    + 0.12 * (t * 7.3 + i as f32 * 1.9).cos()
                    + 0.5 * beat)
                    * (1. - 0.45 * x);
            }
        } else {
            self.spectrum
                .read(crate::backend::eq(), &pages::edges(), &mut self.levels);
        }
        before != self.levels
    }

    fn rail_btn(
        &self,
        id: &'static str,
        icon: Icon,
        tip: &'static str,
        on: bool,
        cx: &mut Context<Self>,
        f: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        div()
            .id(id)
            .size(px(46.))
            .flex_shrink_0()
            .rounded(px(14.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(on, |d| d.bg(c(PANEL)))
            .when(!on, |d| d.hover(|s| s.bg(c(G_HOVER))))
            .child(svg().path(icon.path()).size(px(23.)).text_color(c(if on {
                ACCENT
            } else {
                G_TEXT
            })))
            .tooltip(move |_, cx| cx.new(|_| deck::Tip(tip.into())).into())
            .on_click(cx.listener(move |this, _, window, cx| {
                f(this, window, cx);
                cx.notify();
            }))
            .into_any_element()
    }

    fn render_rail(&self, library: bool, vw: f32, cx: &mut Context<Self>) -> AnyElement {
        let r = &self.route;
        let initial = self
            .user
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        let nav = |route: Route| {
            move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                this.navigate(route.clone(), cx)
            }
        };
        let room = vw >= LIBRARY_MIN;
        div()
            .w(px(RAIL_W))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .py(px(GAP + 4.))
            .child(
                div()
                    .mb(px(12.))
                    .size(px(44.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path(Icon::logo.path())
                            .size(px(38.))
                            .text_color(c(G_TEXT)),
                    ),
            )
            .child(self.rail_btn(
                "r-home",
                Icon::home,
                tr("Start"),
                *r == Route::Home,
                cx,
                nav(Route::Home),
            ))
            .child(self.rail_btn(
                "r-search",
                Icon::search,
                tr("Szukaj"),
                *r == Route::Search,
                cx,
                |this, window, cx| {
                    this.navigate(Route::Search, cx);
                    window.focus(&this.search.focus_handle(cx));
                },
            ))
            .child(self.rail_btn(
                "r-lib",
                Icon::library,
                tr("Twoja biblioteka"),
                library || *r == Route::Library,
                cx,
                move |this, _, cx| {
                    if room {
                        this.edit_prefs(|p| p.show_library = !p.show_library)
                    } else {
                        this.navigate(Route::Library, cx)
                    }
                },
            ))
            .child(self.rail_btn(
                "r-dj",
                Icon::dj,
                tr("DJ"),
                *r == Route::Dj,
                cx,
                nav(Route::Dj),
            ))
            .child(
                div()
                    .w(px(24.))
                    .h(px(1.))
                    .my(px(6.))
                    .bg(c(G_TEXT).opacity(0.3)),
            )
            .child(self.rail_btn(
                "r-sound",
                Icon::tune,
                tr("Dźwięk"),
                *r == Route::Sound,
                cx,
                nav(Route::Sound),
            ))
            .child(self.rail_btn(
                "r-stats",
                Icon::stats,
                tr("Statystyki"),
                *r == Route::Stats,
                cx,
                nav(Route::Stats),
            ))
            .child(self.rail_btn(
                "r-local",
                Icon::folder,
                tr("Pliki lokalne"),
                *r == Route::Local,
                cx,
                nav(Route::Local),
            ))
            .child(div().flex_1())
            .child(
                div()
                    .id("avatar")
                    .size(px(42.))
                    .flex_shrink_0()
                    .rounded(px(14.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(c(if *r == Route::Settings {
                        PANEL
                    } else {
                        G_HOVER
                    }))
                    .text_color(c(if *r == Route::Settings {
                        ACCENT
                    } else {
                        G_TEXT
                    }))
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(18.))
                    .child(if initial.is_empty() {
                        svg()
                            .path(Icon::settings.path())
                            .size(px(22.))
                            .text_color(c(G_TEXT))
                            .into_any_element()
                    } else {
                        initial.into_any_element()
                    })
                    .tooltip(|_, cx| {
                        cx.new(|_| deck::Tip(tr("Konto i ustawienia").into()))
                            .into()
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Route::Settings, cx))),
            )
            .into_any_element()
    }

    fn render_topbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let arrow = |on: bool| if on { TEXT } else { DIM };
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(20.))
            .py(px(14.))
            .child(self.icon_btn(
                "back",
                Icon::back,
                24.,
                arrow(!self.back.is_empty()),
                cx,
                |this, cx| this.go_back(cx),
            ))
            .child(self.icon_btn(
                "fwd",
                Icon::forward,
                24.,
                arrow(!self.fwd.is_empty()),
                cx,
                |this, cx| this.go_fwd(cx),
            ))
            .child(
                div()
                    .id("searchbox")
                    .ml(px(8.))
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .max_w(px(480.))
                    .h(px(42.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(13.))
                    .bg(c(ELEV))
                    .border_1()
                    .border_color(c(if self.route == Route::Search {
                        ACCENT
                    } else {
                        ELEV
                    }))
                    .hover(|s| s.bg(c(HOVER)))
                    // Capture phase: runs before the text field (which stops the event).
                    .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                        if !matches!(e.button, MouseButton::Left) {
                            return;
                        }
                        window.focus(&this.search.focus_handle(cx));
                        this.navigate(Route::Search, cx);
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        svg()
                            .path(Icon::search.path())
                            .size(px(19.))
                            .flex_shrink_0()
                            .text_color(c(SUB)),
                    )
                    .child(self.search.clone()),
            )
            .child(
                div()
                    .id("open-palette")
                    .ml_auto()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .text_size(px(12.))
                    .text_color(c(SUB))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(ELEV)).text_color(c(TEXT)))
                    .child("Ctrl + K")
                    .tooltip(|_, cx| cx.new(|_| deck::Tip(tr("Paleta poleceń").into())).into())
                    .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx))),
            )
            .child(self.icon_btn(
                "toggle-deck",
                Icon::panel,
                21.,
                if self.deck_shown { ACCENT } else { SUB },
                cx,
                |this, _| this.edit_prefs(|p| p.show_deck = !p.show_deck),
            ))
            .into_any_element()
    }

    fn render_login(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let waiting = self.auth == AuthStatus::WaitingForBrowser;
        let (msg, btn) = match self.auth {
            AuthStatus::Connecting => (tr("Łączenie ze Spotify…"), false),
            AuthStatus::WaitingForBrowser => (
                tr("Dokończ logowanie w przeglądarce, która się otworzyła…"),
                true,
            ),
            _ => (tr("Zaloguj się kontem Spotify"), true),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .px(relative(0.12))
            .gap(px(22.))
            .text_color(c(G_TEXT))
            .child(
                svg()
                    .path(Icon::logo.path())
                    .size(px(108.))
                    .text_color(c(G_TEXT)),
            )
            .child(
                div()
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(76.))
                    .line_height(px(80.))
                    .child("Oxytone"),
            )
            .child(div().text_size(px(17.)).text_color(c(G_SUB)).child(msg))
            .when(btn, |d| {
                d.child(
                    div().flex().child(
                        div()
                            .id("login")
                            .px(px(26.))
                            .py(px(14.))
                            .rounded(px(14.))
                            .bg(c(G_FILL))
                            .text_color(c(G_INK))
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.9))
                            .child(if waiting {
                                tr("Otwórz ponownie przeglądarkę")
                            } else {
                                tr("Zaloguj się przez Spotify")
                            })
                            .on_click(cx.listener(|this, _, _, _| this.send(Cmd::Login))),
                    ),
                )
            })
            .children(self.error.as_ref().map(|(e, _)| {
                div()
                    .max_w(px(640.))
                    .p(px(14.))
                    .rounded(px(12.))
                    .bg(c(PANEL))
                    .text_color(c(HEART))
                    .child(e.clone())
            }))
            .into_any_element()
    }

    // =============================================================== lyrics

    pub(super) fn lyrics_view(&mut self, big: bool, cx: &mut Context<Self>) -> AnyElement {
        let note = |a: &'static str, b: &'static str| {
            div()
                .size_full()
                .p(px(20.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .text_center()
                .gap(px(6.))
                .child(
                    div()
                        .font_family(DISPLAY)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(if big { 30. } else { 18. }))
                        .child(a),
                )
                .child(div().text_color(c(SUB)).text_size(px(13.)).child(b))
                .into_any_element()
        };
        let Some(t) = self.playback.track.clone() else {
            return note(tr("Nic teraz nie gra"), "");
        };
        let data = match self.lyrics.get(&t.id) {
            None => {
                self.lyrics.insert(t.id.clone(), None);
                self.send(Cmd::LoadLyrics(t));
                return Self::loading();
            }
            Some(None) => {
                return note(
                    tr("Brak tekstu"),
                    tr("Nikt jeszcze nie dodał tekstu do tego utworu."),
                );
            }
            Some(Some(d)) => d.clone(),
        };
        let pos = self.position_ms();
        let current = data
            .synced
            .then(|| data.lines.iter().rposition(|(start, _)| *start <= pos))
            .flatten();
        if current != self.lyrics_line {
            self.lyrics_line = current;
            self.lyrics_follow = current.is_some();
        }
        let h = self.lyrics_scroll.clone();
        if let (true, Some(i)) = (self.lyrics_follow, current) {
            // Glide so that the current line sits a bit above the middle.
            if let Some(b) = h.bounds_for_item(i) {
                let view = h.bounds();
                let max = f32::from(h.max_offset().height);
                let want = f32::from(view.origin.y - b.origin.y)
                    + f32::from(view.size.height) * 0.4
                    - f32::from(b.size.height) / 2.;
                let (want, now) = (want.clamp(-max, 0.), f32::from(h.offset().y));
                let next = if (want - now).abs() < 0.75 {
                    want
                } else {
                    now + (want - now) * 0.16
                };
                h.set_offset(gpui::point(px(0.), px(next)));
                self.lyrics_follow = next != want;
            }
        }
        let synced = data.synced;
        let size = if big {
            (self.content_w / 24.).clamp(24., 42.)
        } else {
            17.
        };
        let lines: Vec<AnyElement> = data
            .lines
            .iter()
            .enumerate()
            .map(|(i, (start, words))| {
                let start = *start;
                let color = match current {
                    Some(cur) if i == cur => c(TEXT),
                    Some(cur) if i < cur => c(SUB).opacity(0.55),
                    _ if !synced => c(TEXT),
                    _ => c(SUB),
                };
                div()
                    .id(("lyric", i))
                    .w_full()
                    .py(px(size * 0.24))
                    .text_color(color)
                    .when(synced, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.text_color(c(ACCENT)))
                            .on_click(cx.listener(move |this, _, _, cx| this.seek_to(start, cx)))
                    })
                    .child(if words.is_empty() {
                        "♪".to_string()
                    } else {
                        words.to_string()
                    })
                    .into_any_element()
            })
            .collect();
        let provider = if data.provider.is_empty() {
            "Spotify"
        } else {
            &data.provider
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(if big { "lyrics-big" } else { "lyrics-small" })
                    .track_scroll(&h)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(if big { 32. } else { 16. }))
                    .py(px(12.))
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(size))
                    .line_height(px(size * 1.25))
                    .on_scroll_wheel(cx.listener(|this, _, _, _| this.lyrics_follow = false))
                    .children(lines),
            )
            .child(
                div()
                    .px(px(if big { 32. } else { 16. }))
                    .py(px(10.))
                    .text_size(px(12.))
                    .text_color(c(SUB))
                    .child(trf("Tekst: {}", &[&provider])),
            )
            .into_any_element()
    }

    // ========================================================= local files

    pub(super) fn pick_local_dir(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("Wybierz").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |this, cx| {
                    this.pages.remove(&Route::Local);
                    this.edit_prefs(|p| {
                        p.local_dir = paths.first().map(|p| p.display().to_string())
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn render_local(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.prefs.local_dir.is_some() || crate::platform::demo() {
            return self.render_tracklist(cx);
        }
        self.scroll_page("local")
            .child(div().font_family(DISPLAY).font_weight(FontWeight::BOLD).text_size(px(40.)).line_height(px(46.)).mt(px(4.)).child(tr("Pliki lokalne")))
            .child(div().mt(px(10.)).mb(px(20.)).max_w(px(560.)).text_color(c(SUB)).child(tr(
                "Wskaż folder z muzyką (MP3, FLAC, OGG, WAV, M4A). Teksty z plików .lrc o tej samej nazwie pokażą się same.",
            )))
            .child(div().flex().child(Self::chip("pick-dir", tr("Wybierz folder"), true).py(px(11.)).px(px(20.)).font_weight(FontWeight::BOLD).on_click(cx.listener(|this, _, _, cx| this.pick_local_dir(cx)))))
            .into_any_element()
    }

    // ============================================================ settings

    fn setting(title: &'static str, desc: &'static str, control: impl IntoElement) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().text_size(px(13.)).text_color(c(SUB)).child(desc)),
            )
            .child(control)
    }

    pub(super) fn settings_look(&self, cx: &mut Context<Self>) -> AnyElement {
        let themes = div().flex().flex_wrap().gap(px(10.)).children(
            crate::theme::THEMES.iter().enumerate().map(|(i, t)| {
                let on = self.prefs.theme == t.id;
                // Miniature of the window: ground, sheet and an accent stroke.
                div()
                    .id(("theme", i))
                    .w(px(108.))
                    .cursor_pointer()
                    .child(
                        div()
                            .h(px(66.))
                            .rounded(px(12.))
                            .border_2()
                            .border_color(c(if on { ACCENT } else { LINE }))
                            .bg(c(t.c[0]))
                            .p(px(8.))
                            .pl(px(20.))
                            .child(
                                div()
                                    .size_full()
                                    .rounded(px(7.))
                                    .bg(c(t.c[1]))
                                    .p(px(8.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(div().w(px(34.)).h(px(5.)).rounded_full().bg(c(t.c[5])))
                                    .child(div().w(px(22.)).h(px(5.)).rounded_full().bg(c(t.c[8]))),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(6.))
                            .text_size(px(13.))
                            .text_color(c(if on { TEXT } else { SUB }))
                            .child(tr(t.name)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_prefs(|p| p.theme = t.id.into());
                        cx.notify();
                    }))
            }),
        );
        div()
            .child(Self::section_title(tr("Wygląd")))
            .child(Self::settings_card().child(themes).child(Self::setting(
                tr("Kolor z okładki"),
                tr("Tło okna przybiera kolor okładki granego utworu."),
                Self::switch("cover-accent", self.prefs.cover_accent).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.edit_prefs(|p| p.cover_accent = !p.cover_accent);
                        cx.notify();
                    },
                )),
            )))
            .into_any_element()
    }

    pub(super) fn settings_extras(&self, cx: &mut Context<Self>) -> AnyElement {
        let armed = self
            .stats_armed
            .is_some_and(|t| t.elapsed() < Duration::from_secs(4));
        div()
            .child(Self::section_title(tr("Prywatność i dodatki")))
            .child(
                Self::settings_card()
                    .child(Self::setting(
                        tr("Spotify Connect (eksperymentalne)"),
                        match self.connect_receiver_status {
                            crate::connect::receiver::Status::Off => tr("Wyłączone. Wymaga wbudowanego odtwarzacza i zalogowania."),
                            crate::connect::receiver::Status::Connecting => tr("Oczekiwanie na rejestrację Oxytone w Spotify."),
                            crate::connect::receiver::Status::Registered => tr("Zarejestrowano w Spotify. Zdalne sterowanie dotyczy tylko wczytanego utworu."),
                        },
                        Self::switch("connect-receiver", self.prefs.connect_receiver).on_click(cx.listener(|this, _, _, cx| {
                            this.edit_prefs(|p| p.connect_receiver = !p.connect_receiver);
                            cx.notify();
                        })),
                    ))
                    .child(Self::setting(
                        tr("Teksty z LRCLIB"),
                        tr("Gdy Spotify nie ma tekstu, tytuł, wykonawca i długość utworu trafiają do lrclib.net."),
                        Self::switch("lrclib", self.prefs.lrclib).on_click(cx.listener(|this, _, _, cx| {
                            this.edit_prefs(|p| p.lrclib = !p.lrclib);
                            cx.notify();
                        })),
                    ))
                    .child(Self::setting(
                        tr("Statystyki słuchania"),
                        tr("Zapisywane tylko na tym komputerze."),
                        Self::switch("stats-on", self.prefs.stats).on_click(cx.listener(|this, _, _, cx| {
                            this.edit_prefs(|p| p.stats = !p.stats);
                            cx.notify();
                        })),
                    ))
                    .child(div().flex().child(
                        Self::settings_btn("clear-stats", if armed { tr("Kliknij ponownie, aby usunąć") } else { tr("Usuń statystyki") })
                            .when(armed, |d| d.border_color(c(HEART)).text_color(c(HEART)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.stats_armed.take().is_some_and(|t| t.elapsed() < Duration::from_secs(4)) {
                                    this.send(Cmd::ClearStats);
                                    this.say(tr("Statystyki usunięte"));
                                } else {
                                    this.stats_armed = Some(Instant::now());
                                }
                                cx.notify();
                            })),
                    ))
                    .child(div().h(px(1.)).bg(c(LINE)))
                    .child(
                        div()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Status na Discordzie")))
                            .child(div().mb(px(8.)).text_size(px(13.)).text_color(c(SUB)).child(tr(
                                "Załóż aplikację na discord.com/developers i wklej jej ID. Puste pole wyłącza status.",
                            )))
                            .child(Self::settings_field(self.discord_id.clone(), false)),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn update_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let text = match (&self.update, self.update_pending) {
            (_, true) => tr("Sprawdzam…").to_string(),
            (Some(Some((v, _))), _) => trf("Dostępna wersja {}", &[v]),
            (Some(None), _) => tr("Masz najnowszą wersję").to_string(),
            _ => String::new(),
        };
        let url = self.update.clone().flatten().map(|u| u.1);
        let label = if url.is_some() {
            tr("Pobierz")
        } else {
            tr("Sprawdź aktualizacje")
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .child(format!("Oxytone {}", env!("CARGO_PKG_VERSION")))
            .child(
                Self::settings_btn("check-update", label).on_click(cx.listener(
                    move |this, _, _, cx| {
                        match &url {
                            Some(u) => cx.open_url(u),
                            None => {
                                this.update_pending = true;
                                this.send(Cmd::CheckUpdate);
                            }
                        }
                        cx.notify();
                    },
                )),
            )
            .child(div().text_size(px(13.)).text_color(c(SUB)).child(text))
            .into_any_element()
    }

    /// Strip inside the sheet, under the top bar.
    fn notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let base = || {
            div()
                .flex_shrink_0()
                .mx(px(20.))
                .mb(px(10.))
                .px(px(14.))
                .py(px(9.))
                .rounded(px(12.))
                .bg(c(ELEV))
                .text_size(px(13.))
                .flex()
                .items_center()
                .gap(px(12.))
        };
        if self.playback.elsewhere {
            let what = self
                .playback
                .track
                .as_ref()
                .map(|t| format!(" – {} • {}", t.name, t.artists))
                .unwrap_or_default();
            return Some(
                base()
                    .child(
                        svg()
                            .path(Icon::devices.path())
                            .size(px(18.))
                            .flex_shrink_0()
                            .text_color(c(ACCENT)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(format!("{}{what}", tr("Słuchasz na innym urządzeniu"))),
                    )
                    .child(
                        Self::chip("take-over", tr("Słuchaj tutaj"), true)
                            .on_click(cx.listener(|this, _, _, _| this.send(Cmd::TakeOver))),
                    )
                    .into_any_element(),
            );
        }
        (self.engine.state == EngineState::NotPaired).then(|| {
            base()
                .child(self.engine.status.to_string())
                .into_any_element()
        })
    }

    fn end_drags(&mut self, cx: &mut Context<Self>) {
        if self.sidebar_drag.take().is_some() {
            self.send(Cmd::SaveSidebar(self.sidebar_w));
        }
        self.finish_seek(cx);
        self.vol_drag = false;
        self.eq_dragging = None;
    }
}

/// Average of BGRA pixels, sampled.
pub(super) fn avg_color(bytes: &[u8]) -> Option<Hsla> {
    let (mut sum, mut n) = ([0u64; 3], 0u64);
    for p in bytes.chunks_exact(4).step_by(7) {
        for i in 0..3 {
            sum[i] += p[i] as u64;
        }
        n += 1;
    }
    let f = |v: u64| v as f32 / n as f32 / 255.;
    (n > 0).then(|| {
        gpui::Rgba {
            r: f(sum[2]),
            g: f(sum[1]),
            b: f(sum[0]),
            a: 1.,
        }
        .into()
    })
}

/// Narrowest windows that fit the library drawer and the deck.
const LIBRARY_MIN: f32 = 1180.;
const DECK_MIN: f32 = 1040.;

impl Render for Oxytone {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.frame = self.frame.wrapping_add(1);
        let (b, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
        };
        self.win_seen = Some((
            [
                f32::from(b.origin.x),
                f32::from(b.origin.y),
                f32::from(b.size.width),
                f32::from(b.size.height),
            ],
            maximized,
        ));

        crate::theme::set_cover(
            self.prefs
                .cover_accent
                .then(|| self.playing_color())
                .flatten(),
        );
        let ground = c(BG);
        if self.title_color != Some(ground) {
            self.title_color = Some(ground);
            crate::platform::tint_titlebar("Oxytone", ground.into());
        }

        let vp = window.viewport_size();
        let (vw, vh) = (f32::from(vp.width), f32::from(vp.height));
        self.deck_shown = self.prefs.show_deck && vw >= DECK_MIN;
        let library =
            self.prefs.show_library && vw >= if self.deck_shown { LIBRARY_MIN } else { 900. };
        let deck_w = if self.deck_shown { DECK_W + GAP } else { 0. };
        // Everything around the page, plus its own side padding.
        self.content_w =
            (vw - RAIL_W - GAP - deck_w - if library { self.sidebar_w + 1. } else { 0. } - 49.)
                .max(320.);

        let root = div()
            .size_full()
            .relative()
            .key_context("Oxytone")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &TogglePlay, _, _| this.send(Cmd::TogglePlay)))
            .on_action(cx.listener(|this, _: &NextTrack, _, _| this.send(Cmd::Next)))
            .on_action(cx.listener(|this, _: &PrevTrack, _, _| this.send(Cmd::Prev)))
            .on_action(cx.listener(|this, _: &VolUp, _, cx| {
                this.set_volume(this.playback.volume.saturating_add(u16::MAX / 20), cx)
            }))
            .on_action(cx.listener(|this, _: &VolDown, _, cx| {
                this.set_volume(this.playback.volume.saturating_sub(u16::MAX / 20), cx)
            }))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                window.focus(&this.search.focus_handle(cx));
                this.navigate(Route::Search, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| {
                if this.palette_open {
                    this.close_palette(window, cx)
                } else {
                    this.open_palette(window, cx)
                }
            }))
            .on_action(
                cx.listener(|this, _: &ClosePalette, window, cx| this.close_palette(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleLibrary, _, cx| {
                this.edit_prefs(|p| p.show_library = !p.show_library);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleDeck, _, cx| {
                this.edit_prefs(|p| p.show_deck = !p.show_deck);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleMini, _, cx| this.toggle_mini(cx)))
            .on_action(cx.listener(|this, _: &GoBack, _, cx| this.go_back(cx)))
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    // Clicking outside the search box returns keyboard shortcuts to the app.
                    window.focus(&this.focus);
                    if this.ctx_menu.take().is_some() | this.sleep_menu.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    if this.ctx_menu.take().is_some() | this.sleep_menu.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button != Some(MouseButton::Left) {
                    // The button was released outside the window.
                    this.end_drags(cx);
                    return;
                }
                if let Some((x0, w0)) = this.sidebar_drag {
                    this.sidebar_w =
                        (w0 + f32::from(e.position.x) - x0).clamp(SIDEBAR_MIN, SIDEBAR_MAX);
                    cx.notify();
                } else if this.seek_drag.is_some() {
                    this.seek_drag = this.seek_bounds.get().map(|b| frac_in(b, e.position.x));
                    cx.notify();
                } else if this.vol_drag {
                    this.drag_volume(e.position.x, cx);
                } else {
                    this.eq_drag(e.position.y, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.end_drags(cx)),
            )
            .bg(ground)
            .text_color(c(TEXT))
            .text_size(px(14.))
            .font_family(BODY);

        if self.auth != AuthStatus::LoggedIn {
            return root.child(self.render_login(cx));
        }

        let content = match self.route.clone() {
            Route::Home => self.render_home(cx),
            Route::Search => self.render_search(cx),
            Route::Library => self.render_library(cx),
            Route::Liked | Route::Playlist(_) | Route::Album(_) | Route::Show(_) => {
                self.render_tracklist(cx)
            }
            Route::Artist(_) => self.render_artist(cx),
            Route::Queue => self.render_queue(cx),
            Route::Settings => self.render_settings(cx),
            Route::Dj => self.render_dj(cx),
            Route::Lyrics => self.lyrics_view(true, cx),
            Route::Sound => self.render_sound(cx),
            Route::Stats => self.render_stats(cx),
            Route::Local => self.render_local(cx),
        };
        let drawer = library.then(|| {
            let sidebar = self.render_sidebar(cx);
            div()
                .relative()
                .flex()
                .flex_shrink_0()
                .border_r_1()
                .border_color(c(LINE))
                .child(sidebar)
                .child(
                    div()
                        .id("sidebar-resize")
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right(px(-4.))
                        .w(px(7.))
                        .cursor(gpui::CursorStyle::ResizeLeftRight)
                        .hover(|s| s.bg(c(FILL)))
                        .when(self.sidebar_drag.is_some(), |d| d.bg(c(FILL)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, e: &MouseDownEvent, _, cx| {
                                this.sidebar_drag = Some((f32::from(e.position.x), this.sidebar_w));
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        ),
                )
        });
        let rail = self.render_rail(library, vw, cx);
        let topbar = self.render_topbar(cx);
        let notice = self.notice(cx);
        let deck = self.deck_shown.then(|| self.render_deck(vh, cx));
        let bar = (!self.deck_shown).then(|| self.render_bar(cx));
        if self.lyrics_follow {
            window.request_animation_frame();
        }
        let above = if self.deck_shown { 28. } else { 100. };
        let toast = self.error.as_ref().map(|(e, at)| {
            div()
                .absolute()
                .bottom(px(above))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .px(px(18.))
                        .py(px(12.))
                        .rounded(px(13.))
                        .bg(c(TEXT))
                        .text_color(c(PANEL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .max_w(px(700.))
                        .shadow_lg()
                        .child(e.clone()),
                )
                .with_animation(
                    SharedString::from(format!("toast-{e}-{at:?}")),
                    Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()),
                    move |d, t| d.opacity(t).bottom(px(above - 16. + 16. * t)),
                )
        });

        root.flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(rail)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .mt(px(GAP))
                            .mr(px(GAP))
                            .when(self.deck_shown, |d| d.mb(px(GAP)))
                            .bg(c(PANEL))
                            .rounded(px(20.))
                            .overflow_hidden()
                            .flex()
                            .children(drawer)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(topbar)
                                    .children(notice)
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_h_0()
                                            .relative()
                                            .child(content)
                                            .with_animation(
                                                SharedString::from(format!(
                                                    "page-{:?}",
                                                    self.route
                                                )),
                                                Animation::new(Duration::from_millis(220))
                                                    .with_easing(ease_out_quint()),
                                                |d, t| d.opacity(t).top(px((1. - t) * 10.)),
                                            ),
                                    ),
                            ),
                    )
                    .children(deck.map(|d| {
                        div()
                            .h_full()
                            .py(px(GAP))
                            .pr(px(GAP))
                            .flex_shrink_0()
                            .child(d)
                    })),
            )
            .children(bar)
            .children(toast)
            .children(self.render_ctx_menu(cx))
            .children(self.render_sleep_menu(cx))
            .children(self.render_palette(cx))
    }
}
