//! Command palette (Ctrl+K): jump to anything in the library or run any action by typing.

use super::*;
use crate::i18n::{tr, trf};

type Action = Box<dyn Fn(&mut Oxytone, &mut Window, &mut Context<Oxytone>)>;

struct Entry {
    icon: Icon,
    title: String,
    hint: String,
    run: Action,
}

/// Match quality of `q` in `text` (both lower case); None = no match.
/// Prefix beats word start beats substring beats scattered letters.
fn score(text: &str, q: &str) -> Option<u32> {
    if q.is_empty() {
        return Some(0);
    }
    if let Some(i) = text.find(q) {
        let word = i == 0 || !text[..i].ends_with(char::is_alphanumeric);
        return Some(
            if i == 0 {
                400
            } else if word {
                300
            } else {
                200
            } - text.len().min(99) as u32,
        );
    }
    let mut chars = text.chars();
    q.chars()
        .filter(|c| !c.is_whitespace())
        .all(|c| chars.any(|t| t == c))
        .then(|| 100 - text.len().min(99) as u32)
}

impl Oxytone {
    pub(super) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.auth != AuthStatus::LoggedIn {
            return;
        }
        self.palette_ix = 0;
        self.palette_open = true;
        self.palette.update(cx, |i, cx| i.set_text("", cx));
        window.focus(&self.palette.focus_handle(cx));
        cx.notify();
    }

    pub(super) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        window.focus(&self.focus);
        cx.notify();
    }

    fn palette_entries(&self, cx: &App) -> Vec<Entry> {
        let raw = self.palette.read(cx).content.trim().to_string();
        let q = raw.to_lowercase();
        let mut found: Vec<(u32, Entry)> = Vec::new();
        let mut add = |bonus: u32, icon: Icon, title: String, hint: String, run: Action| {
            if let Some(s) = score(&title.to_lowercase(), &q) {
                found.push((
                    s + bonus,
                    Entry {
                        icon,
                        title,
                        hint,
                        run,
                    },
                ));
            }
        };
        let go = |r: Route| -> Action { Box::new(move |this, _, cx| this.navigate(r.clone(), cx)) };
        let cmd = |f: fn(&mut Self, &mut Context<Self>)| -> Action {
            Box::new(move |this, _, cx| f(this, cx))
        };

        let action = tr("Polecenie");
        let page = tr("Strona");
        for (icon, title, r) in [
            (Icon::home, tr("Start"), Route::Home),
            (Icon::library, tr("Twoja biblioteka"), Route::Library),
            (Icon::heart, tr("Polubione utwory"), Route::Liked),
            (Icon::tune, tr("Dźwięk"), Route::Sound),
            (Icon::stats, tr("Statystyki"), Route::Stats),
            (Icon::folder, tr("Pliki lokalne"), Route::Local),
            (Icon::dj, tr("DJ"), Route::Dj),
            (Icon::mic, tr("Tekst na całym ekranie"), Route::Lyrics),
            (Icon::settings, tr("Ustawienia"), Route::Settings),
        ] {
            add(5, icon, title.into(), page.into(), go(r));
        }
        add(
            6,
            Icon::play,
            tr("Odtwarzaj / wstrzymaj").into(),
            "Space".into(),
            cmd(|t, _| t.send(Cmd::TogglePlay)),
        );
        add(
            6,
            Icon::next,
            tr("Następny utwór").into(),
            "Ctrl →".into(),
            cmd(|t, _| t.send(Cmd::Next)),
        );
        add(
            6,
            Icon::prev,
            tr("Poprzedni utwór").into(),
            "Ctrl ←".into(),
            cmd(|t, _| t.send(Cmd::Prev)),
        );
        add(
            4,
            Icon::shuffle,
            tr("Zmień tryb losowy").into(),
            action.into(),
            cmd(|t, _| t.send(Cmd::ToggleShuffle)),
        );
        add(
            4,
            Icon::repeat,
            tr("Zmień powtarzanie").into(),
            action.into(),
            cmd(|t, _| t.send(Cmd::CycleRepeat)),
        );
        add(
            4,
            Icon::mini,
            tr("Mini odtwarzacz").into(),
            "Ctrl M".into(),
            cmd(|t, cx| t.toggle_mini(cx)),
        );
        add(
            4,
            Icon::nowplaying,
            tr("Pokaż lub ukryj panel odtwarzacza").into(),
            "Ctrl J".into(),
            cmd(|t, _| t.edit_prefs(|p| p.show_deck = !p.show_deck)),
        );
        add(
            4,
            Icon::library,
            tr("Pokaż lub ukryj bibliotekę").into(),
            "Ctrl B".into(),
            cmd(|t, _| t.edit_prefs(|p| p.show_library = !p.show_library)),
        );
        add(
            4,
            Icon::tune,
            tr("Włącz lub wyłącz korektor").into(),
            action.into(),
            cmd(|t, _| t.edit_prefs(|p| p.eq_on = !p.eq_on)),
        );
        for min in [15u64, 30, 60] {
            add(
                3,
                Icon::moon,
                trf("Wyłącz muzykę za {} min", &[&min]),
                action.into(),
                Box::new(move |t, _, _| {
                    t.send(Cmd::SetSleep(Sleep::At(
                        Instant::now() + Duration::from_secs(min * 60),
                    )))
                }),
            );
        }
        if let Some(t) = self
            .playback
            .track
            .clone()
            .filter(|t| t.uri.starts_with("spotify:track:"))
        {
            add(
                4,
                Icon::nowplaying,
                trf("Radio: {}", &[&t.name]),
                action.into(),
                Box::new(move |this, _, _| this.send(Cmd::PlayRadio(t.clone()))),
            );
        }
        for th in &crate::theme::THEMES {
            add(
                2,
                Icon::palette,
                trf("Motyw: {}", &[&tr(th.name)]),
                action.into(),
                Box::new(move |t, _, _| t.edit_prefs(|p| p.theme = th.id.into())),
            );
        }
        if !q.is_empty() {
            if let Some(PageData::Library(l)) = self.pages.get(&Route::Library) {
                for card in l
                    .playlists
                    .iter()
                    .chain(&l.albums)
                    .chain(&l.artists)
                    .chain(&l.shows)
                {
                    let icon = if card.kind == CardKind::Artist {
                        Icon::person
                    } else {
                        Icon::library
                    };
                    add(
                        10,
                        icon,
                        card.title.to_string(),
                        card.subtitle.to_string(),
                        go(card_route(card)),
                    );
                }
            }
            // Tracks of pages that are already loaded.
            let mut seen = HashSet::new();
            for p in self.pages.values() {
                let list: &[Track] = match p {
                    PageData::Tracks(p) => &p.tracks,
                    PageData::Home(h) => &h.recent,
                    PageData::Artist(a) => &a.top_tracks,
                    _ => continue,
                };
                for t in list
                    .iter()
                    .filter(|t| score(&t.name.to_lowercase(), &q).is_some_and(|s| s > 100))
                {
                    if seen.insert(t.uri.clone()) {
                        let t2 = t.clone();
                        add(
                            0,
                            Icon::music,
                            t.name.to_string(),
                            t.artists.to_string(),
                            Box::new(move |this, _, _| {
                                this.send(Cmd::PlayTracks {
                                    tracks: Arc::new(vec![t2.clone()]),
                                    index: 0,
                                    context: None,
                                    context_uri: None,
                                })
                            }),
                        );
                    }
                }
            }
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        let mut out: Vec<Entry> = found.into_iter().map(|f| f.1).take(9).collect();
        if !raw.is_empty() {
            let ask = raw.clone();
            out.push(Entry {
                icon: Icon::dj,
                title: trf("Poproś DJ-a: „{}”", &[&raw]),
                hint: "DJ".into(),
                run: Box::new(move |this, _, cx| {
                    this.navigate(Route::Dj, cx);
                    this.dj_ask(ask.clone(), cx);
                }),
            });
            out.push(Entry {
                icon: Icon::search,
                title: trf("Szukaj „{}” w Spotify", &[&raw]),
                hint: "Spotify".into(),
                run: Box::new(move |this, _, cx| {
                    this.search.update(cx, |i, cx| i.set_text(&raw, cx));
                    this.send(Cmd::Search(raw.clone()));
                    this.navigate(Route::Search, cx);
                }),
            });
        }
        out
    }

    pub(super) fn palette_move(&mut self, down: bool, cx: &mut Context<Self>) {
        let n = self.palette_entries(cx).len().max(1);
        self.palette_ix = if down {
            self.palette_ix + 1
        } else {
            self.palette_ix + n - 1
        } % n;
        cx.notify();
    }

    pub(super) fn palette_run(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut entries = self.palette_entries(cx);
        self.close_palette(window, cx);
        if ix < entries.len() {
            (entries.swap_remove(ix).run)(self, window, cx);
        }
        cx.notify();
    }

    pub(super) fn render_palette(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.palette_open {
            return None;
        }
        let sel = self.palette_ix;
        let rows: Vec<AnyElement> = self
            .palette_entries(cx)
            .into_iter()
            .enumerate()
            .map(|(i, e)| {
                let on = i == sel;
                div()
                    .id(("pal", i))
                    .h(px(42.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(c(FILL)).text_color(c(INK)))
                    .when(!on, |d| d.hover(|s| s.bg(c(HOVER))))
                    .child(
                        svg()
                            .path(e.icon.path())
                            .size(px(18.))
                            .flex_shrink_0()
                            .text_color(c(if on { INK } else { SUB })),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(e.title))
                    .child(
                        div()
                            .flex_shrink_0()
                            .max_w(px(180.))
                            .truncate()
                            .text_size(px(12.))
                            .text_color(c(if on { INK } else { SUB }))
                            .child(e.hint),
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.palette_run(i, window, cx)),
                    )
                    .into_any_element()
            })
            .collect();
        Some(
            div()
                .absolute()
                .size_full()
                .occlude()
                .bg(gpui::hsla(0.67, 0.5, 0.05, 0.55))
                .flex()
                .items_start()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.close_palette(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .key_context("Palette")
                        .mt(px(90.))
                        .w(px(600.))
                        .max_h(px(520.))
                        .p(px(10.))
                        .rounded(px(18.))
                        .bg(c(PANEL))
                        .border_1()
                        .border_color(c(LINE))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_action(
                            cx.listener(|this, _: &PaletteUp, _, cx| this.palette_move(false, cx)),
                        )
                        .on_action(
                            cx.listener(|this, _: &PaletteDown, _, cx| this.palette_move(true, cx)),
                        )
                        .child(
                            div()
                                .h(px(46.))
                                .px(px(12.))
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .text_size(px(17.))
                                .child(
                                    svg()
                                        .path(Icon::search.path())
                                        .size(px(20.))
                                        .flex_shrink_0()
                                        .text_color(c(ACCENT)),
                                )
                                .child(self.palette.clone()),
                        )
                        .children(rows),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::score;

    #[test]
    fn better_matches_score_higher() {
        let s = |t| score(t, "la").unwrap();
        assert!(s("late desk") > s("the late"));
        assert!(s("the late") > s("skala"));
        assert!(s("skala") > s("liga b"));
        assert!(score("polubione", "xyz").is_none());
        assert!(score("late desk", "ldk").is_some());
    }
}
