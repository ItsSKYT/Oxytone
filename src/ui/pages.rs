//! Home, Sound and Statistics pages.

use super::*;
use crate::i18n::{tr, trf};
use oxytone_audio::eq::{EQ_MAX_DB, EqConfig, EqEffect, PRO_FREQ};

const PRESETS: [(&str, [f32; 12]); 9] = [
    ("Płasko", [0.; 12]),
    (
        "Więcej basu",
        [5., 5., 4., 3., 1., 0., 0., 0., 0., 0., 0., 0.],
    ),
    (
        "Mniej basu",
        [-6., -5., -4., -2., -1., 0., 0., 0., 0., 0., 0., 0.],
    ),
    (
        "Wokal",
        [-3., -2., -2., -1., 0., 1.5, 3., 4., 3.5, 2., 0., -1.],
    ),
    ("Jasno", [0., 0., 0., 0., 0., 0., 0., 1., 2.5, 4., 5., 5.]),
    (
        "Rock",
        [4., 3.5, 2.5, 1., -1., -1.5, -0.5, 1., 2.5, 3.5, 4., 4.],
    ),
    (
        "Elektronika",
        [5., 4.5, 3., 0., -1.5, -1., 0., 1., 2., 3., 4., 4.5],
    ),
    (
        "Akustycznie",
        [2., 2., 2., 1.5, 1., 0.5, 1., 1.5, 2., 2., 1.5, 1.],
    ),
    (
        "Cicho i późno",
        [3.5, 3., 2.5, 1.5, 0.5, 0., 0., 0.5, 1., 1.5, 2., 2.],
    ),
];

pub(super) const LEVELS: usize = 48;

/// Band edges for the spectrum: 30 Hz – 16 kHz, evenly spaced by ear.
pub(super) fn edges() -> [f32; LEVELS + 1] {
    std::array::from_fn(|i| 30. * (16_000f32 / 30.).powf(i as f32 / LEVELS as f32))
}

fn fmt_long(ms: u64) -> String {
    let m = ms / 60_000;
    if m >= 60 {
        trf("{} godz. {} min", &[&(m / 60), &(m % 60)])
    } else {
        trf("{} min", &[&m])
    }
}

impl Oxytone {
    fn h1(text: impl Into<SharedString>) -> gpui::Div {
        div()
            .font_family(DISPLAY)
            .text_size(px(40.))
            .line_height(px(46.))
            .font_weight(FontWeight::BOLD)
            .child(text.into())
    }

    pub(super) fn chip(
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        on: bool,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id.into())
            .flex_shrink_0()
            .px(px(14.))
            .py(px(7.))
            .rounded(px(10.))
            .text_size(px(13.))
            .cursor_pointer()
            .bg(c(if on { FILL } else { ELEV }))
            .text_color(c(if on { INK } else { TEXT }))
            .hover(move |s| s.bg(c(if on { FILL_HI } else { HOVER })))
            .child(label.into())
    }

    pub(super) fn switch(id: impl Into<gpui::ElementId>, on: bool) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id.into())
            .flex_shrink_0()
            .w(px(44.))
            .h(px(26.))
            .p(px(3.))
            .rounded_full()
            .cursor_pointer()
            .flex()
            .when(on, |d| d.justify_end())
            .bg(c(if on { FILL } else { DIM }))
            .child(div().size(px(20.)).rounded_full().bg(gpui::white()))
    }

    // ================================================================ home

    pub(super) fn render_home(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(PageData::Home(h)) = self.pages.get(&Route::Home).cloned() else {
            return Self::loading();
        };
        let now = crate::platform::local_time();
        let greet = match now.3 {
            5..=11 => tr("Dzień dobry"),
            12..=17 => tr("@afternoon"),
            _ => tr("Dobry wieczór"),
        };
        let today = self.stats.last_days((now.0, now.1, now.2), 1)[0].1;
        let mut page = self.scroll_page("home").child(
            div()
                .mt(px(4.))
                .mb(px(20.))
                .child(Self::h1(greet))
                .when(today >= 60_000, |d| {
                    d.child(
                        div()
                            .text_color(c(SUB))
                            .child(trf("Dziś z muzyką: {}", &[&fmt_long(today)])),
                    )
                }),
        );
        let mut picks: Vec<Card> = h.recent_contexts.iter().take(7).cloned().collect();
        for p in &h.playlists {
            if picks.len() < 7 && !picks.iter().any(|c| c.id == p.id) {
                picks.push(p.clone());
            }
        }
        if !picks.is_empty() {
            let lead = picks.remove(0);
            let wide = self.content_w > 960.;
            let art = if wide { 172. } else { 132. };
            let cover = self.cover(&lead.image, art, lead.kind == CardKind::Artist, Icon::music);
            let (open, play) = (card_route(&lead), card_route(&lead));
            // The most recent thing gets the brand colour and the biggest target on the page.
            let hero = div()
                .id("hero")
                .flex_1()
                .min_w_0()
                .p(px(16.))
                .rounded(px(18.))
                .bg(c(FILL))
                .text_color(c(INK))
                .cursor_pointer()
                .hover(|s| s.bg(c(FILL_HI)))
                .flex()
                .items_center()
                .gap(px(18.))
                .child(cover)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .opacity(0.85)
                                .child(tr("Wróć do słuchania")),
                        )
                        .child(
                            div()
                                .font_family(DISPLAY)
                                .font_weight(FontWeight::BOLD)
                                .text_size(px(26.))
                                .line_height(px(30.))
                                .line_clamp(2)
                                .child(lead.title.to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .opacity(0.85)
                                .truncate()
                                .child(lead.subtitle.to_string()),
                        )
                        .child(
                            div().flex().mt(px(10.)).child(
                                div()
                                    .id("hero-play")
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .pl(px(12.))
                                    .pr(px(16.))
                                    .py(px(8.))
                                    .rounded(px(10.))
                                    .bg(gpui::white())
                                    .text_color(c(FILL))
                                    .font_weight(FontWeight::BOLD)
                                    .hover(|s| s.opacity(0.9))
                                    .child(
                                        svg()
                                            .path(Icon::play.path())
                                            .size(px(18.))
                                            .text_color(c(FILL)),
                                    )
                                    .child(tr("Odtwarzaj"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.send(Cmd::PlayRoute(play.clone()));
                                    })),
                            ),
                        ),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.navigate(open.clone(), cx)));
            let tiles: Vec<AnyElement> = picks
                .iter()
                .enumerate()
                .map(|(i, card)| {
                    let route = card_route(card);
                    let cover =
                        self.cover(&card.image, 52., card.kind == CardKind::Artist, Icon::music);
                    let group: SharedString = format!("tile-{i}").into();
                    div()
                        .id(("tile", i))
                        .group(group.clone())
                        .w(relative(0.485))
                        .h(px(62.))
                        .p(px(5.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .rounded(px(12.))
                        .bg(c(ELEV))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(HOVER)))
                        .child(cover)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .line_clamp(2)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(card.title.to_string()),
                        )
                        .child(
                            div()
                                .mr(px(4.))
                                .opacity(0.)
                                .group_hover(group, |s| s.opacity(1.))
                                .child(Self::play_fab(("tile-play", i), 32., route.clone(), cx)),
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.navigate(route.clone(), cx)),
                        )
                        .into_any_element()
                })
                .collect();
            page = page.child(
                div()
                    .flex()
                    .when(!wide, |d| d.flex_col())
                    .gap(px(12.))
                    .child(hero)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .justify_between()
                            .content_between()
                            .gap_y(px(9.))
                            .children(tiles),
                    ),
            );
        }
        if !h.recent.is_empty() {
            page = page
                .child(Self::section_title(tr("Ostatnio grane utwory")))
                .child(self.render_track_section(
                    ListSrc::Recent,
                    &h.recent,
                    5,
                    self.content_w > 640.,
                    cx,
                ));
        }
        if !h.top_tracks.is_empty() {
            page = page
                .child(Self::section_title(tr(
                    "Twoje topowe utwory w tym miesiącu",
                )))
                .child(self.render_track_section(ListSrc::Top, &h.top_tracks, 10, true, cx));
        }
        page.child(self.shelf("home-pl", tr("Twoje playlisty"), &h.playlists, cx))
            .child(self.shelf(
                "top-artist",
                tr("Obserwowani wykonawcy"),
                &h.top_artists,
                cx,
            ))
            .child(self.shelf("new-rel", tr("Twoje albumy"), &h.new_releases, cx))
            .into_any_element()
    }

    // ================================================================ sound

    fn set_band(&mut self, i: usize, y: Pixels) {
        let Some(b) = self.eq_bounds[i].get() else {
            return;
        };
        let f = 1. - (f32::from(y - b.origin.y) / f32::from(b.size.height).max(1.)).clamp(0., 1.);
        let db = ((f * 2. - 1.) * EQ_MAX_DB * 2.).round() / 2.;
        if self.prefs.eq_gains[i] != db || !self.prefs.eq_on {
            self.edit_prefs(|p| {
                p.eq_gains[i] = db;
                p.eq_on = true;
            });
        }
    }

    pub(super) fn eq_drag(&mut self, y: Pixels, cx: &mut Context<Self>) {
        if let Some(i) = self.eq_dragging {
            self.set_band(i, y);
            cx.notify();
        }
    }

    pub(super) fn render_sound(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.prefs.clone();
        let builtin = self.engine.kind == EngineKind::Builtin;
        let (levels, cfg) = (
            self.levels,
            EqConfig {
                enabled: p.eq_on,
                gains: p.eq_gains,
                preamp: Some(0.),
                ..Default::default()
            },
        );
        let on = p.eq_on;
        // Live spectrum with the response curve over it.
        let graph = canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                let at = |x: f32, y: f32| gpui::point(b.origin.x + px(x), b.origin.y + px(y));
                let step = w / LEVELS as f32;
                for (i, l) in levels.iter().enumerate() {
                    let bar = (l * h * 0.92).max(3.);
                    window.paint_quad(
                        gpui::fill(
                            Bounds::new(
                                at(i as f32 * step + 2., h - bar),
                                gpui::size(px(step - 4.), px(bar)),
                            ),
                            c(FILL),
                        )
                        .corner_radii(px(3.)),
                    );
                }
                let freqs: [f32; 97] =
                    std::array::from_fn(|i| 30. * (16_000f32 / 30.).powf(i as f32 / 96.));
                let mut db = [0f32; 97];
                if on {
                    cfg.response_db(48_000., &freqs, &mut db);
                }
                let mut path = gpui::PathBuilder::stroke(px(2.5));
                for (i, d) in db.iter().enumerate() {
                    let pt = at(
                        w * i as f32 / 96.,
                        h / 2. - (d / (EQ_MAX_DB * 4.)).clamp(-0.48, 0.48) * h,
                    );
                    if i == 0 {
                        path.move_to(pt)
                    } else {
                        path.line_to(pt)
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, c(if on { ACCENT } else { DIM }));
                }
            },
        )
        .absolute()
        .size_full();
        let graph = div().relative().h(px(150.)).child(graph);

        let presets =
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .children(PRESETS.iter().enumerate().map(|(i, (name, gains))| {
                    Self::chip(("preset", i), tr(name), on && p.eq_gains == *gains).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.edit_prefs(|p| {
                                p.eq_gains = *gains;
                                p.eq_on = true;
                            });
                            cx.notify();
                        }),
                    )
                }));

        let bands = div().flex().justify_between().children((0..12).map(|i| {
            let db = p.eq_gains[i];
            let bounds = self.eq_bounds[i].clone();
            let f = PRO_FREQ[i];
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(c(SUB))
                        .child(if db == 0. {
                            "0".into()
                        } else {
                            format!("{db:+}")
                        }),
                )
                .child(
                    div()
                        .id(("band", i))
                        .w(px(30.))
                        .h(px(150.))
                        .relative()
                        .cursor_pointer()
                        .child(
                            canvas(
                                move |b, _, _| bounds.set(Some(b)),
                                move |b, _, window, _| {
                                    let (w, h) =
                                        (f32::from(b.size.width), f32::from(b.size.height));
                                    let at = |x: f32, y: f32| {
                                        gpui::point(b.origin.x + px(x), b.origin.y + px(y))
                                    };
                                    let y = h / 2. - db / (EQ_MAX_DB * 2.) * h;
                                    let mut rect = |x: f32, y: f32, w: f32, h: f32, color| {
                                        window.paint_quad(
                                            gpui::fill(
                                                Bounds::new(at(x, y), gpui::size(px(w), px(h))),
                                                color,
                                            )
                                            .corner_radii(px(w.min(h) / 2.)),
                                        )
                                    };
                                    rect(w / 2. - 3., 0., 6., h, c(LINE));
                                    let col = c(if on { FILL_HI } else { DIM });
                                    rect(
                                        w / 2. - 3.,
                                        y.min(h / 2.),
                                        6.,
                                        (y - h / 2.).abs().max(1.),
                                        col,
                                    );
                                    rect(
                                        w / 2. - 11.,
                                        y.clamp(5., h - 5.) - 5.,
                                        22.,
                                        10.,
                                        c(if on { TEXT } else { SUB }),
                                    );
                                },
                            )
                            .absolute()
                            .size_full(),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                this.eq_dragging = Some(i);
                                this.set_band(i, e.position.y);
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(c(SUB))
                        .child(if f >= 1000. {
                            format!("{}k", f / 1000.)
                        } else {
                            format!("{f}")
                        }),
                )
        }));

        let fx_names = [
            tr("Brak"),
            tr("Pod wodą"),
            tr("Fala pod wodą"),
            "Lo-Fi",
            tr("Telefon"),
            tr("Echo"),
            tr("Chorus"),
            tr("Pogłos"),
        ];
        let effects = div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children((0..EqEffect::ALL.len()).map(|i| {
                Self::chip(("fx", i), fx_names[i], p.effect == i).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.edit_prefs(|p| p.effect = i);
                        cx.notify();
                    },
                ))
            }));

        let mut outs: Vec<(Option<String>, String)> =
            vec![(None, tr("Domyślne urządzenie systemu").into())];
        outs.extend(
            self.outputs
                .iter()
                .map(|(id, name)| (Some(id.clone()), name.clone())),
        );
        let outputs =
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .children(outs.into_iter().enumerate().map(|(i, (id, name))| {
                    Self::chip(("out", i), name, p.output == id).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.edit_prefs(|p| p.output = id.clone());
                            cx.notify();
                        },
                    ))
                }));

        self.scroll_page("sound")
            .child(Self::h1(tr("Dźwięk")).mt(px(4.)).mb(px(18.)))
            .when(!builtin, |d| {
                d.child(div().mb(px(14.)).text_color(c(HEART)).child(tr("Korektor, efekty i wybór wyjścia działają z wbudowanym silnikiem. Zmień silnik w Ustawieniach.")))
            })
            .child(
                Self::settings_card()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().font_weight(FontWeight::BOLD).text_size(px(16.)).child(tr("Korektor")))
                            .child(Self::switch("eq-on", on).on_click(cx.listener(|this, _, _, cx| {
                                this.edit_prefs(|p| p.eq_on = !p.eq_on);
                                cx.notify();
                            }))),
                    )
                    .child(graph)
                    .child(presets)
                    .child(bands),
            )
            .child(Self::section_title(tr("Efekty")))
            .child(effects)
            .child(Self::section_title(tr("Wyjście audio")))
            .child(outputs)
            .child(div().h(px(24.)))
            .into_any_element()
    }

    // ================================================================ statistics

    pub(super) fn render_stats(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let s = self.stats.clone();
        let now = crate::platform::local_time();
        let today = (now.0, now.1, now.2);
        let head = Self::h1(tr("Statystyki")).mt(px(4.));
        let note = div()
            .mb(px(20.))
            .text_color(c(SUB))
            .child(tr("Liczone na tym komputerze i nigdzie niewysyłane."));
        if s.total_ms() == 0 {
            return self
                .scroll_page("stats")
                .child(head)
                .child(note)
                .child(div().child(if self.prefs.stats {
                    tr("Puść coś – pierwsze liczby pojawią się po chwili.")
                } else {
                    tr("Statystyki są wyłączone. Włączysz je w Ustawieniach.")
                }))
                .into_any_element();
        }
        let figure = |value: String, label: &'static str| {
            div()
                .flex_1()
                .min_w(px(88.))
                .child(
                    div()
                        .font_family(DISPLAY)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(if self.content_w > 640. { 30. } else { 22. }))
                        .line_height(px(36.))
                        .whitespace_nowrap()
                        .child(value),
                )
                .child(div().text_size(px(13.)).text_color(c(SUB)).child(label))
        };
        let week: u64 = s.last_days(today, 7).iter().map(|d| d.1).sum();
        let figures = div()
            .flex()
            .flex_wrap()
            .gap(px(16.))
            .child(figure(fmt_long(s.last_days(today, 1)[0].1), tr("dzisiaj")))
            .child(figure(fmt_long(week), tr("ostatnie 7 dni")))
            .child(figure(fmt_long(s.total_ms()), tr("łącznie")))
            .child(figure(s.streak(today).to_string(), tr("dni z rzędu")));

        // ---- calendar: one column per week, Monday on top
        let weekday = (crate::stats::to_days(today) + 3).rem_euclid(7);
        let weeks = (((self.content_w - 40.) / 19.) as i64).clamp(12, 53);
        let days = s.last_days(today, (weeks - 1) * 7 + weekday + 1);
        let max = days.iter().map(|d| d.1).max().unwrap_or(1).max(1);
        let grid = div()
            .flex()
            .gap(px(3.))
            .children(days.chunks(7).enumerate().map(|(w, chunk)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .children(chunk.iter().enumerate().map(|(i, &((y, m, d), ms))| {
                        let tip: SharedString =
                            format!("{d:02}.{m:02}.{y} – {}", fmt_long(ms)).into();
                        div()
                            .id(("day", w * 7 + i))
                            .size(px(16.))
                            .rounded(px(4.))
                            .bg(if ms == 0 {
                                c(ELEV)
                            } else {
                                c(FILL_HI).opacity(0.3 + 0.7 * (ms as f32 / max as f32))
                            })
                            .tooltip(move |_, cx| cx.new(|_| deck::Tip(tip.clone())).into())
                    }))
            }));

        // ---- hours of the day
        let peak = s.hours.iter().copied().max().unwrap_or(1).max(1);
        let hours = div()
            .flex()
            .items_end()
            .gap(px(4.))
            .children(s.hours.iter().enumerate().map(|(h, &ms)| {
                let tip: SharedString = format!("{h}:00 – {}", fmt_long(ms)).into();
                div()
                    .id(("hour", h))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .w_full()
                            .h(px(3. + 87. * ms as f32 / peak as f32))
                            .rounded(px(4.))
                            .bg(c(if ms == peak { FILL_HI } else { HOVER })),
                    )
                    .child(
                        div()
                            .h(px(14.))
                            .text_size(px(10.))
                            .text_color(c(SUB))
                            .child(if h % 6 == 0 {
                                h.to_string()
                            } else {
                                String::new()
                            }),
                    )
                    .tooltip(move |_, cx| cx.new(|_| deck::Tip(tip.clone())).into())
            }));

        let top: Vec<(Track, u32)> = s
            .top_tracks(10)
            .into_iter()
            .map(|(uri, t)| (t.track(uri), t.plays))
            .collect();
        let list: Arc<Vec<Track>> = Arc::new(top.iter().map(|t| t.0.clone()).collect());
        let tracks: Vec<AnyElement> = top
            .iter()
            .enumerate()
            .map(|(i, (t, plays))| {
                let cover = self.cover(&t.image, 40., false, Icon::music);
                let list = list.clone();
                div()
                    .id(("stat-track", i))
                    .h(px(52.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(HOVER)))
                    .child(cover)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(t.name.to_string()))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(c(SUB))
                                    .child(t.artists.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(c(SUB))
                            .text_size(px(13.))
                            .child(trf("{} odtw.", &[plays])),
                    )
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.send(Cmd::PlayTracks {
                            tracks: list.clone(),
                            index: i,
                            context: Some(tr("Najczęściej grane").into()),
                            context_uri: None,
                        })
                    }))
                    .into_any_element()
            })
            .collect();
        let artists = s.top_artists(10);
        let most = artists.first().map_or(1, |a| a.2).max(1);
        let artists: Vec<AnyElement> = artists
            .into_iter()
            .enumerate()
            .map(|(i, (name, id, ms))| {
                div()
                    .id(("stat-artist", i))
                    .h(px(52.))
                    .px(px(8.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(5.))
                    .rounded(px(10.))
                    .when(id.is_some(), |d| {
                        d.cursor_pointer().hover(|s| s.bg(c(HOVER)))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap(px(8.))
                            .child(div().truncate().child(name))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(13.))
                                    .text_color(c(SUB))
                                    .child(fmt_long(ms)),
                            ),
                    )
                    .child(
                        div().h(px(4.)).rounded_full().bg(c(ELEV)).child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(c(FILL_HI))
                                .w(relative(ms as f32 / most as f32)),
                        ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(id) = &id {
                            this.navigate(Route::Artist(id.as_str().into()), cx);
                        }
                    }))
                    .into_any_element()
            })
            .collect();
        let wide = self.content_w > 700.;
        self.scroll_page("stats")
            .child(head)
            .child(note)
            .child(figures)
            .child(Self::section_title(tr("Dzień po dniu")))
            .child(grid)
            .child(Self::section_title(tr("O jakiej porze słuchasz")))
            .child(hours)
            .child(
                div()
                    .flex()
                    .when(!wide, |d| d.flex_col())
                    .gap(px(24.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Self::section_title(tr("Najczęściej grane")))
                            .children(tracks),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Self::section_title(tr("Wykonawcy według czasu")))
                            .children(artists),
                    ),
            )
            .into_any_element()
    }
}
