//! The DJ page: a stage that shows what the DJ says word by word, the conversation, and a prompt box.

use super::*;
use crate::i18n::{tr, trf};

const IDEAS: [&str; 5] = [
    "Synthwave na późną noc",
    "Melodyjne techno na poranny trening",
    "Moje dawne ulubione",
    "Nowi artyści, którzy mi się spodobają",
    "Spokojny jazz do gotowania",
];

impl Oxytone {
    pub(super) fn dj_ask(&mut self, text: String, cx: &mut Context<Self>) {
        let text = text.trim().to_string();
        self.dj_input.update(cx, |i, cx| i.set_text("", cx));
        self.send(Cmd::Dj((!text.is_empty()).then_some(text)));
        cx.notify();
    }

    /// The DJ page needs a fast clock while something on its stage moves.
    pub(super) fn dj_moves(&mut self) -> bool {
        self.route == Route::Dj && (self.update_levels() || self.dj.busy)
    }

    fn stage_btn(
        id: &'static str,
        icon: Icon,
        label: &str,
        main: bool,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(8.))
            .px(px(16.))
            .h(px(40.))
            .rounded(px(12.))
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .when(main, |d| d.bg(c(INK)).text_color(c(FILL)))
            .when(!main, |d| d.bg(c(FILL_HI)).text_color(c(INK)))
            .hover(|s| s.opacity(0.88))
            .child(svg().path(icon.path()).size(px(18.)).text_color(c(if main {
                FILL
            } else {
                INK
            })))
            .child(label.to_string())
    }

    pub(super) fn render_dj(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.playback.clone();
        let busy = self.dj.busy;
        let on_air = p.is_dj && p.track.is_some();
        let track = p.track.clone().filter(|_| on_air);
        let talking = track.as_ref().is_some_and(|t| t.is_clip());
        let waited = self.dj_since.elapsed();

        let status = if busy && waited < Duration::from_millis(1400) {
            tr("Prośba wysłana")
        } else if busy {
            tr("DJ dobiera muzykę…")
        } else if talking {
            tr("DJ mówi")
        } else if on_air && p.playing {
            tr("Na antenie")
        } else if on_air {
            tr("Wstrzymane")
        } else {
            tr("Gotowy")
        };

        // ------------------------------------------------ stage
        let voice = self.dj.feed.iter().rev().find_map(|l| match l {
            DjLine::Voice(t) => Some(t.clone()),
            _ => None,
        });
        let words = |text: &str, done: f32| {
            let size = if text.chars().count() > 190 { 22. } else { 29. };
            let total = text.chars().count().max(1) as f32;
            let mut at = 0f32;
            let words: Vec<AnyElement> = text
                .split_whitespace()
                .map(|w| {
                    let start = at / total;
                    at += w.chars().count() as f32 + 1.;
                    div()
                        .opacity(if start <= done { 1. } else { 0.42 })
                        .child(w.to_string())
                        .into_any_element()
                })
                .collect();
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(size * 0.26))
                .font_family(DISPLAY)
                .font_weight(FontWeight::BOLD)
                .text_size(px(size))
                .line_height(px(size * 1.28))
                .children(words)
        };
        let line = |text: String| {
            div()
                .font_family(DISPLAY)
                .font_weight(FontWeight::BOLD)
                .text_size(px(34.))
                .line_height(px(41.))
                .child(text)
        };
        let body = match (&track, voice) {
            _ if busy => line(tr("Chwila, szukam czegoś dla Ciebie.").into()),
            (Some(t), Some(v)) if talking => {
                // The voice starts at once and usually ends a moment before the clip does.
                let done = self.position_ms() as f32 / (t.duration_ms.max(1) as f32 * 0.96);
                words(&v, done)
            }
            (Some(t), _) => div()
                .flex()
                .items_center()
                .gap(px(18.))
                .child(self.cover(&big_cover(&t.image), 104., false, Icon::music))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(line(t.name.to_string()).truncate())
                        .child(div().text_size(px(16.)).opacity(0.8).truncate().child(t.artists.to_string())),
                ),
            _ => div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(line(tr("Powiedz DJ-owi, na co masz ochotę.").into()))
                .child(div().text_size(px(15.)).opacity(0.82).max_w(px(560.)).child(tr(
                    "Ułoży set, zapowie go głosem i będzie dobierał kolejne utwory, dopóki go nie zatrzymasz.",
                ))),
        };

        let mut buttons = div().flex().items_center().flex_wrap().gap(px(10.));
        if on_air {
            let (icon, label) = if p.playing {
                (Icon::pause, tr("Wstrzymaj"))
            } else {
                (Icon::play, tr("Wznów"))
            };
            buttons = buttons
                .child(
                    Self::stage_btn("dj-toggle", icon, label, true)
                        .on_click(cx.listener(|this, _, _, _| this.send(Cmd::TogglePlay))),
                )
                .child(
                    Self::stage_btn("dj-skip", Icon::next, tr("Zmień klimat"), false)
                        .on_click(cx.listener(|this, _, _, _| this.send(Cmd::DjSkip))),
                );
        } else {
            buttons = buttons.child(
                Self::stage_btn("dj-start", Icon::play, tr("Niech DJ wybierze"), true)
                    .when(busy, |d| d.opacity(0.5))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.dj.busy {
                            this.dj_ask(String::new(), cx);
                        }
                    })),
            );
        }
        let talk = self.prefs.dj_voice;
        let speech = div()
            .id("dj-voice")
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .text_size(px(13.))
            .child(tr("Głos DJ-a"))
            .child(
                div()
                    .w(px(40.))
                    .h(px(24.))
                    .p(px(3.))
                    .rounded_full()
                    .flex()
                    .when(talk, |d| d.justify_end())
                    .bg(c(INK).opacity(if talk { 1. } else { 0.3 }))
                    .child(div().size(px(18.)).rounded_full().bg(c(FILL))),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.edit_prefs(|p| p.dj_voice = !p.dj_voice);
                cx.notify();
            }));

        let levels = self.levels;
        let clock = waited.as_secs_f32();
        let bars = canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                let (left, w) = (24., w - 48.);
                let step = w / levels.len() as f32;
                for (i, l) in levels.iter().enumerate() {
                    // While a set is prepared a wave walks across instead of the spectrum.
                    let l = if busy {
                        0.12 + 0.3 * (0.5 + 0.5 * (clock * 4. - i as f32 * 0.32).sin()).powi(3)
                    } else {
                        *l
                    };
                    let bar = l * h * 0.8;
                    let o = gpui::point(
                        b.origin.x + px(left + i as f32 * step + 2.),
                        b.origin.y + px(h - bar),
                    );
                    window.paint_quad(
                        gpui::fill(
                            Bounds::new(o, gpui::size(px(step - 4.), px(bar))),
                            c(INK).opacity(0.1),
                        )
                        .corner_radii(px(3.)),
                    );
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        // Before the first request there is no conversation, so the stage takes its place.
        let quiet = self.dj.feed.is_empty();
        let stage = div()
            .relative()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .min_h(px(270.))
            .when(quiet, |d| d.flex_1().mb(px(18.)))
            .overflow_hidden()
            .rounded(px(20.))
            .bg(c(FILL))
            .text_color(c(INK))
            .child(bars)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .p(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        svg()
                                            .path(Icon::dj.path())
                                            .size(px(20.))
                                            .text_color(c(INK)),
                                    )
                                    .child(div().font_weight(FontWeight::BOLD).child(status)),
                            )
                            .child(speech),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(body),
                    )
                    .child(buttons),
            );

        // ------------------------------------------------ conversation
        let lines: Vec<AnyElement> = self
            .dj
            .feed
            .iter()
            .map(|l| {
                let row = div().flex().w_full();
                match l {
                    DjLine::You(t) => row.justify_end().child(
                        div()
                            .max_w(relative(0.75))
                            .px(px(14.))
                            .py(px(9.))
                            .rounded(px(14.))
                            .bg(c(ELEV))
                            .child(t.to_string()),
                    ),
                    DjLine::Voice(t) => row
                        .gap(px(12.))
                        .child(
                            svg()
                                .path(Icon::dj.path())
                                .size(px(18.))
                                .mt(px(2.))
                                .flex_shrink_0()
                                .text_color(c(ACCENT)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .max_w(px(640.))
                                .line_height(px(21.))
                                .child(t.to_string()),
                        ),
                    DjLine::Note(t) => row
                        .pl(px(30.))
                        .text_color(c(SUB))
                        .child(div().flex_1().min_w_0().child(t.to_string())),
                    DjLine::Error(t) => row
                        .pl(px(30.))
                        .text_color(c(HEART))
                        .child(div().flex_1().min_w_0().child(t.to_string())),
                }
                .into_any_element()
            })
            .collect();
        let feed = div()
            .id("dj-feed")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.dj_scroll)
            .py(px(18.))
            .px(px(4.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .children(lines);

        // ------------------------------------------------ prompt
        // One scrolling row once the conversation needs the room.
        let mut ideas = div()
            .id("dj-ideas")
            .flex()
            .gap(px(8.))
            .when(quiet, |d| d.flex_wrap())
            .when(!quiet, |d| d.overflow_x_scroll());
        for (i, idea) in IDEAS.iter().enumerate() {
            ideas = ideas.child(
                Self::chip(("dj-idea", i), tr(idea), false)
                    .on_click(cx.listener(move |this, _, _, cx| this.dj_ask(tr(idea).into(), cx))),
            );
        }
        if on_air {
            ideas = ideas.child(
                Self::chip("dj-pick", tr("Niech DJ wybierze"), false)
                    .on_click(cx.listener(|this, _, _, cx| this.dj_ask(String::new(), cx))),
            );
        }
        let typed = self.dj_input.read(cx).content.trim().chars().count();
        let over = typed > crate::dj::MAX_PROMPT;
        let send = div()
            .id("dj-send")
            .flex()
            .flex_shrink_0()
            .items_center()
            .px(px(16.))
            .h(px(38.))
            .rounded(px(11.))
            .font_weight(FontWeight::BOLD)
            .bg(c(FILL))
            .text_color(c(INK))
            .when(typed == 0 || over, |d| d.opacity(0.4))
            .when(typed > 0 && !over, |d| {
                d.cursor_pointer().hover(|s| s.bg(c(FILL_HI)))
            })
            .child(tr("Wyślij"))
            .on_click(cx.listener(|this, _, _, cx| this.dj_submit(cx)));
        let prompt = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(52.))
            .pl(px(18.))
            .pr(px(7.))
            .rounded(px(16.))
            .bg(c(ELEV))
            .border_1()
            .border_color(c(if over { HEART } else { LINE }))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(15.))
                    .child(self.dj_input.clone()),
            )
            .when(over, |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(12.))
                        .text_color(c(HEART))
                        .child(trf("{} / 500", &[&typed])),
                )
            })
            .child(send);

        div()
            .size_full()
            .flex()
            .flex_col()
            .p(px(24.))
            .child(stage)
            .when(!quiet, |d| d.child(feed))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(ideas)
                    .child(prompt),
            )
            .into_any_element()
    }

    pub(super) fn dj_submit(&mut self, cx: &mut Context<Self>) {
        let text = self.dj_input.read(cx).content.trim().to_string();
        if !text.is_empty() && text.chars().count() <= crate::dj::MAX_PROMPT {
            self.dj_ask(text, cx);
        }
    }
}
