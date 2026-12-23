//! The player: a vertical deck on the window ground, or a bar when the deck is hidden.

use super::*;
use crate::i18n::{tr, trf};

/// Spotify cover ids carry the size; ask for the 300 px variant of a list thumbnail.
pub(super) fn big_cover(url: &Option<Str>) -> Option<Str> {
    url.as_ref()
        .map(|u| u.replace("ab67616d00004851", "ab67616d00001e02").into())
}

pub(super) const DECK_W: f32 = 336.;

impl Oxytone {
    fn ground_btn(
        &self,
        id: &'static str,
        icon: Icon,
        size: f32,
        on: bool,
        tip: &'static str,
        cx: &mut Context<Self>,
        f: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex_shrink_0()
            .p(px(6.))
            .rounded(px(9.))
            .cursor_pointer()
            .when(on, |d| d.bg(c(G_HOVER)))
            .hover(|s| s.bg(c(G_HOVER)))
            .child(svg().path(icon.path()).size(px(size)).text_color(c(if on {
                G_TEXT
            } else {
                G_SUB
            })))
            .tooltip(move |_, cx| cx.new(|_| Tip(tip.into())).into())
            .on_click(cx.listener(move |this, e: &ClickEvent, w, cx| {
                f(this, e, w, cx);
                cx.notify();
            }))
    }

    fn transport(&self, big: f32, cx: &mut Context<Self>) -> gpui::Div {
        let p = &self.playback;
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(self.ground_btn(
                "shuffle",
                if p.shuffle_mode == 2 {
                    Icon::smart_shuffle
                } else {
                    Icon::shuffle
                },
                19.,
                p.shuffle_mode > 0,
                tr("Losowo"),
                cx,
                |this, _, _, _| {
                    this.playback.shuffle_mode = (this.playback.shuffle_mode + 1) % 3;
                    this.playback.shuffle = this.playback.shuffle_mode > 0;
                    this.send(Cmd::ToggleShuffle)
                },
            ))
            .child(self.ground_btn(
                "prev",
                Icon::prev,
                24.,
                false,
                tr("Poprzedni"),
                cx,
                |this, _, _, _| this.send(Cmd::Prev),
            ))
            .child(
                div()
                    .id("playpause")
                    .flex_shrink_0()
                    .size(px(big))
                    .rounded_full()
                    .bg(c(G_FILL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .when(p.loading, |d| d.opacity(0.6))
                    .child(
                        svg()
                            .path(if p.playing { Icon::pause } else { Icon::play }.path())
                            .size(px(big * 0.5))
                            .text_color(c(G_INK)),
                    )
                    .on_click(cx.listener(|this, _, _, _| this.send(Cmd::TogglePlay))),
            )
            .child(self.ground_btn(
                "next",
                Icon::next,
                24.,
                false,
                tr("Następny"),
                cx,
                |this, _, _, _| this.send(Cmd::Next),
            ))
            .child(self.ground_btn(
                "repeat",
                if p.repeat == Repeat::One {
                    Icon::repeat_one
                } else {
                    Icon::repeat
                },
                19.,
                p.repeat != Repeat::Off,
                tr("Powtarzanie"),
                cx,
                |this, _, _, _| {
                    this.playback.repeat = this.playback.repeat.cycle();
                    this.send(Cmd::CycleRepeat)
                },
            ))
    }

    /// Seek bar with the A–B range. Dragging previews the position; releasing seeks.
    fn seek_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let dur = self
            .playback
            .track
            .as_ref()
            .map_or(0, |t| t.duration_ms)
            .max(1) as f32;
        let pos = self
            .seek_drag
            .map_or(self.position_ms() as f32 / dur, |f| f);
        let ab = self.playback.ab;
        let bounds = self.seek_bounds.clone();
        div()
            .id("seek")
            .group("seek")
            .flex_1()
            .h(px(20.))
            .relative()
            .cursor_pointer()
            .child(
                canvas(
                    move |b, _, _| bounds.set(Some(b)),
                    move |b, _, window, _| {
                        let (w, h) = (f32::from(b.size.width), 6.);
                        let y = b.origin.y + (b.size.height - px(h)) / 2.;
                        let mut bar = |from: f32, to: f32, h: f32, color: Hsla| {
                            if to > from {
                                let o =
                                    gpui::point(b.origin.x + px(w * from), y + px((6. - h) / 2.));
                                window.paint_quad(
                                    gpui::fill(
                                        Bounds::new(o, gpui::size(px(w * (to - from)), px(h))),
                                        color,
                                    )
                                    .corner_radii(px(h / 2.)),
                                );
                            }
                        };
                        bar(0., 1., h, c(G_TEXT).opacity(0.25));
                        if let Some(a) = ab.0 {
                            let a = a as f32 / dur;
                            bar(
                                a,
                                ab.1.map_or(a + 3. / w, |b| b as f32 / dur),
                                12.,
                                c(G_TEXT).opacity(0.35),
                            );
                        }
                        bar(0., pos.max(h / w), h, c(G_TEXT));
                        bar(pos - 3. / w, pos + 3. / w, 16., c(G_TEXT));
                    },
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    if let (Some(b), true) = (this.seek_bounds.get(), this.playback.track.is_some())
                    {
                        this.seek_drag = Some(frac_in(b, e.position.x));
                        cx.notify();
                    }
                }),
            )
            .into_any_element()
    }

    pub(super) fn finish_seek(&mut self, cx: &mut Context<Self>) {
        if let (Some(f), Some(t)) = (self.seek_drag.take(), &self.playback.track) {
            let ms = (f * t.duration_ms as f32) as u32;
            self.seek_to(ms, cx);
        }
    }

    pub(super) fn seek_to(&mut self, ms: u32, cx: &mut Context<Self>) {
        self.playback.position_ms = ms;
        self.pb_at = Instant::now();
        self.send(Cmd::Seek(ms));
        cx.notify();
    }

    fn times(&self) -> (String, String) {
        let dur = self.playback.track.as_ref().map_or(0, |t| t.duration_ms);
        let pos = self
            .seek_drag
            .map_or(self.position_ms(), |f| (f * dur as f32) as u32);
        (
            fmt_duration(pos),
            format!("-{}", fmt_duration(dur.saturating_sub(pos))),
        )
    }

    fn volume(&self, w: Option<f32>, cx: &mut Context<Self>) -> gpui::Div {
        let v = self.playback.volume as f32 / u16::MAX as f32;
        let bounds = self.vol_bounds.clone();
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .when_some(w, |d, w| d.w(px(w)))
            .child(self.ground_btn(
                "mute",
                if self.playback.volume == 0 {
                    Icon::mute
                } else {
                    Icon::volume
                },
                18.,
                false,
                tr("Wycisz"),
                cx,
                |this, _, _, cx| {
                    if let Some(v) = this.muted_from.take() {
                        this.set_volume(v, cx);
                    } else {
                        let v = this.playback.volume;
                        this.set_volume(0, cx);
                        this.muted_from = Some(v);
                    }
                },
            ))
            .child(
                div()
                    .id("volume")
                    .flex_1()
                    .h(px(18.))
                    .flex()
                    .items_center()
                    .relative()
                    .cursor_pointer()
                    .child(
                        div()
                            .w_full()
                            .h(px(4.))
                            .rounded_full()
                            .bg(c(G_TEXT).opacity(0.25))
                            .child(div().h_full().w(relative(v)).rounded_full().bg(c(G_TEXT))),
                    )
                    .child(
                        canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, _, cx| {
                            this.vol_drag = true;
                            this.drag_volume(e.position.x, cx);
                        }),
                    )
                    .on_scroll_wheel(cx.listener(|this, e: &gpui::ScrollWheelEvent, _, cx| {
                        let up = f32::from(e.delta.pixel_delta(px(16.)).y) > 0.;
                        let v = this.playback.volume;
                        let step = u16::MAX / 40;
                        this.set_volume(
                            if up {
                                v.saturating_add(step)
                            } else {
                                v.saturating_sub(step)
                            },
                            cx,
                        );
                    })),
            )
    }

    pub(super) fn drag_volume(&mut self, x: Pixels, cx: &mut Context<Self>) {
        if let Some(b) = self.vol_bounds.get() {
            self.set_volume((frac_in(b, x) * u16::MAX as f32) as u16, cx);
        }
    }

    fn like_btn(&self, t: &Track, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let saved = self.saved.get(&t.id).copied().unwrap_or(false);
        let id = t.id.clone();
        (!t.is_local()).then(|| {
            self.ground_btn(
                "np-like",
                if saved {
                    Icon::heart
                } else {
                    Icon::heart_outline
                },
                20.,
                saved,
                tr("Polub"),
                cx,
                move |this, _, _, _| {
                    this.saved.insert(id.clone(), !saved);
                    this.send(Cmd::SetSaved(id.clone(), !saved));
                },
            )
        })
    }

    fn title_block(&self, t: &Track, size: f32, cx: &mut Context<Self>) -> gpui::Div {
        let album = t.album_id.clone().map(Route::Album);
        let artist = t.artist_id.clone().map(Route::Artist);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("np-title")
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(size))
                    .line_height(px(size * 1.25))
                    .truncate()
                    .when(album.is_some(), |d| {
                        d.cursor_pointer().hover(|s| s.underline())
                    })
                    .child(t.name.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(r) = album.clone() {
                            this.navigate(r, cx);
                        }
                    })),
            )
            .child(
                div()
                    .id("np-artist")
                    .truncate()
                    .text_size(px(13.))
                    .text_color(c(G_SUB))
                    .when(artist.is_some(), |d| {
                        d.cursor_pointer().hover(|s| s.underline())
                    })
                    .child(t.artists.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(r) = artist.clone() {
                            this.navigate(r, cx);
                        }
                    })),
            )
    }

    /// A–B repeat, sleep timer, sound, full lyrics, mini window.
    fn tools(&self, cx: &mut Context<Self>) -> gpui::Div {
        let ab = self.playback.ab;
        let sleep = self.playback.sleep;
        let left = match sleep {
            Sleep::At(t) => Some(
                t.saturating_duration_since(Instant::now())
                    .as_secs()
                    .div_ceil(60),
            ),
            _ => None,
        };
        let ab_label = match ab {
            (None, _) => "A–B",
            (Some(_), None) => "A–…",
            _ => "A–B ×",
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id("ab")
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(9.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(if ab.0.is_some() { G_TEXT } else { G_SUB }))
                    .when(ab.0.is_some(), |d| d.bg(c(G_HOVER)))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(G_HOVER)))
                    .child(ab_label)
                    .tooltip(|_, cx| {
                        cx.new(
                            |_| Tip(tr("Pętla: pierwszy klik – początek, drugi – koniec").into()),
                        )
                        .into()
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.playback.track.is_none() {
                            return;
                        }
                        let pos = this.position_ms();
                        let ab = match this.playback.ab {
                            (None, _) => (Some(pos), None),
                            (Some(a), None) if pos > a + 500 => (Some(a), Some(pos)),
                            _ => (None, None),
                        };
                        this.playback.ab = ab;
                        this.send(Cmd::SetAb(ab.0, ab.1));
                        cx.notify();
                    })),
            )
            .child(
                self.ground_btn(
                    "sleep",
                    Icon::moon,
                    18.,
                    sleep != Sleep::Off,
                    tr("Wyłącznik czasowy"),
                    cx,
                    |this, e, _, _| {
                        this.sleep_menu = Some(e.position());
                    },
                )
                .flex()
                .items_center()
                .gap(px(4.))
                .children(left.map(|m| div().text_size(px(11.)).child(format!("{m}′")))),
            )
            .child(self.ground_btn(
                "tool-sound",
                Icon::tune,
                18.,
                self.prefs.eq_on || self.prefs.effect > 0,
                tr("Dźwięk"),
                cx,
                |this, _, _, cx| this.navigate(Route::Sound, cx),
            ))
            .child(self.ground_btn(
                "tool-lyrics",
                Icon::mic,
                18.,
                self.route == Route::Lyrics,
                tr("Tekst na całym ekranie"),
                cx,
                |this, _, _, cx| {
                    if this.route == Route::Lyrics {
                        this.go_back(cx);
                    } else {
                        this.navigate(Route::Lyrics, cx);
                    }
                },
            ))
            .child(self.ground_btn(
                "tool-mini",
                Icon::mini,
                18.,
                false,
                tr("Mini odtwarzacz"),
                cx,
                |this, _, _, cx| this.toggle_mini(cx),
            ))
    }

    pub(super) fn render_deck(&mut self, vh: f32, cx: &mut Context<Self>) -> AnyElement {
        let track = self.playback.track.clone();
        let size = (vh * 0.31).clamp(104., 296.);
        let art = match &track {
            Some(t) => {
                let cover = self.cover(&big_cover(&t.image), size, false, track_icon(t));
                div()
                    .rounded(px(14.))
                    .shadow_lg()
                    .child(cover)
                    .with_animation(
                        SharedString::from(format!("deck-{}", t.uri)),
                        Animation::new(Duration::from_millis(320)).with_easing(ease_out_quint()),
                        |d, t| d.opacity(0.3 + 0.7 * t),
                    )
                    .into_any_element()
            }
            None => div()
                .size(px(size))
                .rounded(px(14.))
                .bg(c(G_HOVER))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(Icon::logo.path())
                        .size(px(size * 0.4))
                        .text_color(c(G_SUB)),
                )
                .into_any_element(),
        };
        let (pos, left) = self.times();
        let title = match &track {
            Some(t) => div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(self.title_block(t, 20., cx))
                .children(self.like_btn(t, cx)),
            None => div().child(
                div()
                    .text_color(c(G_SUB))
                    .child(tr("Wybierz coś do posłuchania")),
            ),
        };
        let format = self.playback.format.clone().unwrap_or_default();
        let top = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .px(px(8.))
            .child(div().flex().justify_center().child(art))
            .child(title)
            .child(
                div().flex().flex_col().child(self.seek_bar(cx)).child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(11.))
                        .text_color(c(G_SUB))
                        .child(pos)
                        .child(div().truncate().child(format.to_string()))
                        .child(left),
                ),
            )
            .child(self.transport(50., cx))
            .child(self.tools(cx))
            .child(self.volume(None, cx));

        // ---- tabs under the player
        let tab = if self.route == Route::Lyrics && self.deck_tab == DeckTab::Lyrics {
            DeckTab::Queue
        } else {
            self.deck_tab
        };
        let tabs = [
            (DeckTab::Queue, tr("Kolejka")),
            (DeckTab::Lyrics, tr("Tekst")),
            (DeckTab::Devices, tr("Urządzenia")),
            (DeckTab::Friends, tr("Znajomi")),
        ];
        let head = div()
            .flex()
            .flex_shrink_0()
            .px(px(8.))
            .pt(px(8.))
            .gap(px(2.))
            .children(tabs.into_iter().enumerate().map(|(i, (t, label))| {
                let on = t == tab;
                div()
                    .id(("deck-tab", i))
                    .px(px(9.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .text_color(c(if on { TEXT } else { SUB }))
                    .when(on, |d| d.bg(c(ELEV)))
                    .hover(|s| s.text_color(c(TEXT)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_tab(t, cx)))
            }));
        let body = match tab {
            DeckTab::Queue => self.render_queue(cx),
            DeckTab::Lyrics => self.lyrics_view(false, cx),
            DeckTab::Devices => self.render_devices(cx),
            DeckTab::Friends => self.render_friends(cx),
        };
        div()
            .w(px(DECK_W))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_color(c(G_TEXT))
            .child(top)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(18.))
                    .overflow_hidden()
                    .bg(c(PANEL))
                    .text_color(c(TEXT))
                    .flex()
                    .flex_col()
                    .child(head)
                    .child(div().flex_1().min_h_0().child(body)),
            )
            .into_any_element()
    }

    pub(super) fn open_tab(&mut self, t: DeckTab, cx: &mut Context<Self>) {
        self.deck_tab = t;
        match t {
            DeckTab::Devices => self.send(Cmd::LoadDevices),
            DeckTab::Friends => self.send(Cmd::LoadFriends),
            _ => {}
        }
        cx.notify();
    }

    /// Bottom bar, shown when the deck is hidden or the window is narrow.
    pub(super) fn render_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let track = self.playback.track.clone();
        let (pos, left) = self.times();
        let mut info = div()
            .w(px(250.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(12.))
            .min_w_0();
        if let Some(t) = &track {
            let cover = self.cover(&t.image, 52., false, track_icon(t));
            info = info
                .child(cover)
                .child(self.title_block(t, 15., cx))
                .children(self.like_btn(t, cx));
        }
        div()
            .h(px(84.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(18.))
            .pl(px(16.))
            .pr(px(16.))
            .text_color(c(G_TEXT))
            .child(info)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(self.transport(38., cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(11.))
                            .text_color(c(G_SUB))
                            .child(div().w(px(38.)).text_right().child(pos))
                            .child(self.seek_bar(cx))
                            .child(div().w(px(42.)).child(left)),
                    ),
            )
            .child(
                div()
                    .w(px(210.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(self.tools(cx))
                    .child(self.volume(None, cx)),
            )
            .into_any_element()
    }

    pub(super) fn render_sleep_menu(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pos = self.sleep_menu?;
        let mut items: Vec<AnyElement> = Vec::new();
        for (i, min) in [10u64, 20, 30, 45, 60, 90].into_iter().enumerate() {
            items.push(Self::menu_item(
                ("sleep-m", i),
                trf("Za {} min", &[&min]),
                cx,
                move |this, _| {
                    let s = Sleep::At(Instant::now() + Duration::from_secs(min * 60));
                    this.playback.sleep = s;
                    this.send(Cmd::SetSleep(s));
                    this.say(trf("Muzyka ucichnie za {} min", &[&min]));
                },
            ));
        }
        items.push(Self::menu_item(
            "sleep-track",
            tr("Po tym utworze"),
            cx,
            |this, _| {
                this.playback.sleep = Sleep::EndOfTrack;
                this.send(Cmd::SetSleep(Sleep::EndOfTrack));
            },
        ));
        if self.playback.sleep != Sleep::Off {
            items.push(Self::menu_item(
                "sleep-off",
                tr("Wyłącz"),
                cx,
                |this, _| {
                    this.playback.sleep = Sleep::Off;
                    this.send(Cmd::SetSleep(Sleep::Off));
                },
            ));
        }
        Some(Self::menu_frame(pos, items))
    }

    // ------------------------------------------------------------ mini window

    pub(super) fn toggle_mini(&mut self, cx: &mut Context<Self>) {
        if let Some(w) = self.mini.take() {
            if w.update(cx, |_, window, _| window.remove_window()).is_ok() {
                return;
            }
        }
        let app = cx.entity();
        let opts = gpui::WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                gpui::size(px(340.), px(124.)),
                cx,
            ))),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(MINI_TITLE.into()),
                appears_transparent: true,
                ..Default::default()
            }),
            kind: gpui::WindowKind::PopUp,
            is_resizable: false,
            ..Default::default()
        };
        // Opening a window draws it at once, which reads this entity: wait until it is free.
        cx.defer(move |cx| {
            let handle = cx.open_window(opts, |_, cx| {
                cx.new(|cx| {
                    cx.observe(&app, |_, _, cx| cx.notify()).detach();
                    Mini { app: app.clone() }
                })
            });
            match handle {
                Ok(h) => {
                    crate::platform::keep_on_top(MINI_TITLE);
                    app.update(cx, |this, _| this.mini = Some(h));
                }
                Err(e) => log::warn!("mini window: {e}"),
            }
        });
    }
}

pub(super) const MINI_TITLE: &str = "Oxytone Mini";

/// Small always-on-top player that shares the state of the main window.
pub(super) struct Mini {
    app: Entity<Oxytone>,
}

impl Render for Mini {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (track, playing, frac, cover) = self.app.update(cx, |app, _| {
            let t = app.playback.track.clone();
            let cover = app.cover(
                &t.as_ref().and_then(|t| big_cover(&t.image)),
                104.,
                false,
                Icon::music,
            );
            let frac = t.as_ref().map_or(0., |t| {
                app.position_ms() as f32 / t.duration_ms.max(1) as f32
            });
            (t, app.playback.playing, frac, cover)
        });
        let btn =
            |id: &'static str, icon: Icon, size: f32, cmd: fn() -> Cmd, cx: &mut Context<Self>| {
                div()
                    .id(id)
                    .p(px(6.))
                    .rounded(px(9.))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(G_HOVER)))
                    .child(svg().path(icon.path()).size(px(size)).text_color(c(G_TEXT)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| this.app.read(cx).send(cmd())))
            };
        let (name, artists) = track
            .map(|t| (t.name.to_string(), t.artists.to_string()))
            .unwrap_or_default();
        div()
            .size_full()
            .bg(c(BG))
            .text_color(c(G_TEXT))
            .font_family(BODY)
            .text_size(px(13.))
            .p(px(10.))
            .flex()
            .items_center()
            .gap(px(12.))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .window_control_area(gpui::WindowControlArea::Drag)
            .child(cover)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(DISPLAY)
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(16.))
                                    .child(name),
                            )
                            .child(
                                div()
                                    .id("mini-close")
                                    .occlude()
                                    .p(px(4.))
                                    .rounded(px(7.))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(c(G_HOVER)))
                                    .child(
                                        svg()
                                            .path(Icon::close.path())
                                            .size(px(14.))
                                            .text_color(c(G_SUB)),
                                    )
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.app.update(cx, |a, _| a.mini = None);
                                        window.remove_window();
                                    })),
                            ),
                    )
                    .child(div().truncate().text_color(c(G_SUB)).child(artists))
                    .child(
                        div()
                            .flex()
                            .occlude()
                            .items_center()
                            .gap(px(6.))
                            .child(btn("mini-prev", Icon::prev, 20., || Cmd::Prev, cx))
                            .child(btn(
                                "mini-play",
                                if playing { Icon::pause } else { Icon::play },
                                26.,
                                || Cmd::TogglePlay,
                                cx,
                            ))
                            .child(btn("mini-next", Icon::next, 20., || Cmd::Next, cx)),
                    )
                    .child(
                        div()
                            .h(px(4.))
                            .rounded_full()
                            .bg(c(G_TEXT).opacity(0.25))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(frac))
                                    .rounded_full()
                                    .bg(c(G_TEXT)),
                            ),
                    ),
            )
    }
}

/// Tooltip bubble.
pub(super) struct Tip(pub SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(9.))
            .py(px(5.))
            .rounded(px(8.))
            .bg(c(ELEV))
            .border_1()
            .border_color(c(LINE))
            .text_color(c(TEXT))
            .font_family(BODY)
            .text_size(px(12.))
            .child(self.0.clone())
    }
}
