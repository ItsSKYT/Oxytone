//! Colour themes. UI code names colours by role; the value comes from the active theme.
//! Roles are numbers above 0xffffff so they fit wherever a plain hex colour does.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use gpui::{Hsla, rgb};

const ROLE: u32 = 0x0100_0000;
/// Window ground: the rail and the player sit directly on it. `G_*` roles are for things on it.
pub const BG: u32 = ROLE;
/// Sheets with content.
pub const PANEL: u32 = ROLE + 1;
/// Fields, chips, menus.
pub const ELEV: u32 = ROLE + 2;
pub const HOVER: u32 = ROLE + 3;
pub const LINE: u32 = ROLE + 4;
pub const TEXT: u32 = ROLE + 5;
pub const SUB: u32 = ROLE + 6;
pub const DIM: u32 = ROLE + 7;
/// Accent for text and icons on a sheet.
pub const ACCENT: u32 = ROLE + 8;
/// Accent as a fill (buttons, selected chips), and hovered.
pub const FILL: u32 = ROLE + 9;
pub const FILL_HI: u32 = ROLE + 10;
/// Text and icons on top of FILL.
pub const INK: u32 = ROLE + 11;
pub const HEART: u32 = ROLE + 12;
pub const G_TEXT: u32 = ROLE + 13;
pub const G_SUB: u32 = ROLE + 14;
pub const G_HOVER: u32 = ROLE + 15;
/// The big play button on the ground and the glyph inside it.
pub const G_FILL: u32 = ROLE + 16;
pub const G_INK: u32 = ROLE + 17;
const N: usize = 18;

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub light: bool,
    pub c: [u32; N],
}

#[rustfmt::skip]
pub const THEMES: [Theme; 6] = [
    //                                                              BG        PANEL     ELEV      HOVER     LINE      TEXT      SUB       DIM       ACCENT    FILL      FILL_HI   INK       HEART     G_TEXT    G_SUB     G_HOVER   G_FILL    G_INK
    Theme { id: "indigo",   name: "Indygo",       light: false, c: [0x4f46e5, 0x12112b, 0x1f1d42, 0x2a2757, 0x262350, 0xf5f5ff, 0xb4b5dc, 0x7a7ab0, 0xa5b4fc, 0x4f46e5, 0x6366f1, 0xffffff, 0xfb7185, 0xffffff, 0xdfe3ff, 0x6259ee, 0xffffff, 0x4338ca] },
    Theme { id: "daylight", name: "Indygo jasne", light: true,  c: [0x4f46e5, 0xffffff, 0xeef0ff, 0xe2e5ff, 0xdfe2fb, 0x1a1840, 0x55547e, 0x8f8fb5, 0x4f46e5, 0x4f46e5, 0x4338ca, 0xffffff, 0xe11d48, 0xffffff, 0xdfe3ff, 0x6259ee, 0xffffff, 0x4338ca] },
    Theme { id: "midnight", name: "Indygo nocą",  light: false, c: [0x090815, 0x131127, 0x1f1d3c, 0x2a274f, 0x242143, 0xf5f5ff, 0xb0b0d2, 0x74749f, 0xa5b4fc, 0x4f46e5, 0x6366f1, 0xffffff, 0xfb7185, 0xf5f5ff, 0xb0b0d2, 0x1f1d3c, 0x4f46e5, 0xffffff] },
    Theme { id: "lagoon",   name: "Laguna",       light: false, c: [0x0f766e, 0x0b1f22, 0x15302f, 0x1e403e, 0x1b3937, 0xeefaf7, 0xa6c8c3, 0x6b928d, 0x5eead4, 0x0f766e, 0x0e8a80, 0xffffff, 0xfda4af, 0xffffff, 0xd9f5f0, 0x1d857d, 0xffffff, 0x115e59] },
    Theme { id: "copper",   name: "Miedź",        light: false, c: [0xa8431f, 0x22130f, 0x351f18, 0x452a21, 0x3e261e, 0xfdf3ee, 0xd8b6a8, 0x9c7868, 0xfdba8c, 0xa8431f, 0xc2521f, 0xffffff, 0xfda4af, 0xffffff, 0xffe6da, 0xb95430, 0xffffff, 0x8a3517] },
    Theme { id: "graphite", name: "Grafit",       light: false, c: [0x000000, 0x111113, 0x1d1d20, 0x2a2a2e, 0x27272b, 0xf4f4f5, 0xa9a9b2, 0x71717a, 0xa5b4fc, 0x4f46e5, 0x6366f1, 0xffffff, 0xfb7185, 0xf4f4f5, 0xa9a9b2, 0x1d1d20, 0xf4f4f5, 0x111113] },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);
/// Hue and saturation of the current cover, packed (0 = follow the theme).
static COVER: AtomicU32 = AtomicU32::new(0);

pub fn current() -> &'static Theme {
    &THEMES[CURRENT.load(Ordering::Relaxed).min(THEMES.len() - 1)]
}

pub fn set(id: &str) {
    CURRENT.store(THEMES.iter().position(|t| t.id == id).unwrap_or(0), Ordering::Relaxed);
}

/// Colours the ground and the accents after a cover; None goes back to the theme.
pub fn set_cover(color: Option<Hsla>) {
    let v = color.filter(|h| h.s > 0.12).map_or(0, |h| {
        1 << 31 | ((h.h.clamp(0., 1.) * 1023.) as u32) << 10 | (h.s.clamp(0.4, 0.7) * 1023.) as u32
    });
    COVER.store(v, Ordering::Relaxed);
}

/// Role or plain hex → colour.
pub fn c(v: u32) -> Hsla {
    if v < ROLE {
        return rgb(v).into();
    }
    let t = current();
    let cover = COVER.load(Ordering::Relaxed);
    if cover != 0 {
        // Lightness is fixed per role, so white text stays readable whatever the cover.
        let l = match v {
            BG | FILL => Some(0.27),
            G_HOVER | FILL_HI => Some(0.33),
            G_INK => Some(0.22),
            ACCENT => Some(if t.light { 0.30 } else { 0.78 }),
            G_FILL | G_TEXT | INK => return gpui::white(),
            G_SUB => return gpui::hsla(0., 0., 1., 0.82),
            _ => None,
        };
        if let Some(l) = l {
            return gpui::hsla((cover >> 10 & 1023) as f32 / 1023., (cover & 1023) as f32 / 1023., l, 1.);
        }
    }
    rgb(t.c[(v - ROLE) as usize]).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(v: u32) -> f32 {
        let f = |s: u32| {
            let x = ((v >> s) & 255) as f32 / 255.;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
    }
    fn contrast(a: u32, b: u32) -> f32 {
        let (a, b) = (lum(a), lum(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_theme_is_readable() {
        let at = |t: &Theme, role: u32| t.c[(role - ROLE) as usize];
        for t in &THEMES {
            for ground in [PANEL, ELEV] {
                assert!(contrast(at(t, TEXT), at(t, ground)) >= 7., "{} text", t.id);
                assert!(contrast(at(t, SUB), at(t, ground)) >= 4.5, "{} sub", t.id);
                assert!(contrast(at(t, ACCENT), at(t, ground)) >= 4.5, "{} accent", t.id);
            }
            assert!(contrast(at(t, G_TEXT), at(t, BG)) >= 4.5, "{} ground text", t.id);
            assert!(contrast(at(t, G_SUB), at(t, BG)) >= 4.5, "{} ground sub {}", t.id, contrast(at(t, G_SUB), at(t, BG)));
            assert!(contrast(at(t, INK), at(t, FILL)) >= 4.5, "{} ink", t.id);
            assert!(contrast(at(t, G_INK), at(t, G_FILL)) >= 4.5, "{} ground ink", t.id);
        }
    }
}
