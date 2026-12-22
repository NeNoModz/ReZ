//! ReZ Neon Dusk overlay theme, matching the launcher: every colour and every
//! metric the overlay's panels are drawn with, in one place. A near-black
//! warm graphite ground, ivory and soft-grey text, a violet accent
//! used for the active page, section capitals, the monogram and bars,
//! hairlines rather than heavy borders, rounded corners.
//!
//! Colours are display (sRGB) values; metrics are pixels before scaling.

/// An sRGB colour.
pub type Rgb = [u8; 3];

// --- Ground -----------------------------------------------------------------

/// The panel's ground, a vertical gradient top to bottom.
pub const GROUND_TOP: Rgb = [22, 11, 34];
pub const GROUND_BOTTOM: Rgb = [8, 6, 13];
/// The F1 menu's header band and its sidebar.
pub const HEADER: Rgb = [17, 12, 26];
pub const SIDEBAR: Rgb = [11, 8, 18];
/// The footer band (key hints).
pub const FOOTER: Rgb = [10, 7, 16];
/// A selected row / active page, lifted with a warm tint.
pub const LIFT: Rgb = [44, 18, 51];
/// The 1px line just inside the top border, a soft bevel.
pub const BEVEL: Rgb = [48, 35, 64];

// --- Lines ------------------------------------------------------------------

/// The border around a panel and the sidebar's edge.
pub const HAIRLINE: Rgb = [58, 42, 74];
/// A rule between sections (faded to the ground at its ends).
pub const RULE: Rgb = [42, 32, 54];
/// A meter's empty track.
pub const TRACK: Rgb = [30, 22, 42];

// --- Accent -----------------------------------------------------------------

/// ReZ violet, the primary accent (legacy token name retained).
pub const GOLD: Rgb = [166, 117, 255];
/// The accent lit: values, the active page's name.
pub const GOLD_LIGHT: Rgb = [211, 188, 255];
/// The accent in shadow: the start of a gold bar's gradient, the monogram's box.
pub const GOLD_DEEP: Rgb = [104, 61, 179];
/// ReZ lilac, the second accent: the brand's `BY REZ` and the active
/// page's underline only.
pub const SUNSET: Rgb = [209, 130, 255];

// --- Text -------------------------------------------------------------------

pub const IVORY: Rgb = [247, 239, 250];
pub const TEXT: Rgb = [201, 191, 212];
pub const DIM: Rgb = [164, 151, 180];

// --- Status -----------------------------------------------------------------

/// Takes effect at once.
pub const SAGE: Rgb = [95, 240, 208];
/// Takes effect at the next start.
pub const AMBER: Rgb = [255, 179, 92];
/// Fixed by the environment; a hitch in the frame graph.
pub const ROSE: Rgb = [255, 107, 107];
/// The frame-time graph's ordinary bars.
pub const GRAPH: Rgb = [166, 117, 255];
/// Frame generation's presented rate.
pub const GENERATED: Rgb = [95, 240, 208];

// --- Metrics (before scaling) -----------------------------------------------

/// A cell of the grid: the smoothed glyph (10 x 18) and a pixel of space on
/// either side.
pub const CELL_W: u32 = 12;
pub const GLYPH_W: u32 = 10;
pub const GLYPH_H: u32 = 18;
/// Where a glyph's baseline is, rows from its top.
pub const BASELINE: u32 = 14;

/// The F1 menu.
pub const MENU_MARGIN: u32 = 20;
pub const MENU_ROW: u32 = 26;
pub const MENU_RADIUS: u32 = 10;
/// The header band (brand) and the footer band (hints).
pub const TITLE_H: u32 = 52;
pub const FOOTER_H: u32 = 32;
pub const RULE_H: u32 = 12;
/// The sidebar's navigation rows, and the space above the first.
pub const NAV_ROW: u32 = 34;
pub const NAV_TOP: u32 = 14;

/// The F9 HUD and the compact pipelines card.
pub const HUD_MARGIN: u32 = 14;
pub const HUD_ROW: u32 = 22;
pub const HUD_RADIUS: u32 = 8;

/// The centred loading card.
pub const CARD_MARGIN: u32 = 28;
pub const CARD_ROW: u32 = 28;
pub const CARD_RADIUS: u32 = 12;

/// A selected row's gold bar, and its inset from the row's top and bottom.
pub const ACCENT_BAR: u32 = 2;
pub const ACCENT_INSET: u32 = 4;

/// Type sizes, times the font's: the brand, section capitals (drawn smaller
/// but advancing a whole cell, so tracked out), the sidebar's pages.
pub const BRAND_SIZE: f32 = 1.5;
pub const CAPS_SIZE: f32 = 0.75;
pub const NAV_SIZE: f32 = 0.875;

/// The relative luminance of `c` (WCAG 2.x).
pub fn luminance(c: Rgb) -> f32 {
    let lin = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// The WCAG contrast ratio of `a` on `b`.
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every text colour stays readable (WCAG 2.2 AA, 4.5:1) on every ground
    /// it is drawn on, including the selected row's lift.
    #[test]
    fn should_keep_aa_contrast_when_text_sits_on_any_ground() {
        for ground in [GROUND_TOP, GROUND_BOTTOM, HEADER, SIDEBAR, FOOTER, LIFT] {
            for (name, text) in [
                ("ivory", IVORY),
                ("text", TEXT),
                ("dim", DIM),
                ("gold", GOLD),
                ("gold light", GOLD_LIGHT),
                ("sunset", SUNSET),
                ("sage", SAGE),
                ("amber", AMBER),
                ("rose", ROSE),
            ] {
                let ratio = contrast(text, ground);
                assert!(ratio >= 4.5, "{name} on {ground:?}: {ratio:.2}");
            }
        }
    }

    #[test]
    fn should_keep_hairlines_quiet_but_visible_when_on_the_ground() {
        let ratio = contrast(HAIRLINE, GROUND_BOTTOM);
        assert!((1.4..3.0).contains(&ratio), "{ratio:.2}");
    }
}

/// ReZ "Neon Dusk": the F10 menu's and the F9 panel's own tokens
/// (the grid panels keep the colours above).
pub mod neon {
    use super::Rgb;

    pub const GROUND: Rgb = [8, 6, 13];
    pub const GROUND_TOP: Rgb = [22, 11, 34];
    pub const SIDE: Rgb = [11, 8, 18];
    pub const CARD: Rgb = [17, 12, 26];
    pub const CARD_LIFT: Rgb = [44, 18, 51];
    pub const LINE: Rgb = [58, 42, 74];
    pub const IVORY: Rgb = [247, 239, 250];
    pub const TEXT: Rgb = [201, 191, 212];
    pub const DIM: Rgb = [164, 151, 180];
    pub const GOLD: Rgb = [211, 188, 255];
    pub const PINK: Rgb = [166, 117, 255];
    pub const CYAN: Rgb = [139, 172, 255];
    pub const VIOLET: Rgb = [209, 130, 255];
    pub const MINT: Rgb = [95, 240, 208];
    pub const AMBER: Rgb = [255, 179, 92];
    pub const RED: Rgb = [255, 107, 107];
}

#[cfg(test)]
#[test]
fn neon_text_keeps_aa_contrast_on_its_grounds() {
    use neon::*;
    for ground in [GROUND, GROUND_TOP, SIDE, CARD, CARD_LIFT] {
        for (name, text) in [("ivory", IVORY), ("text", TEXT), ("dim", DIM), ("gold", GOLD), ("pink", PINK), ("cyan", CYAN), ("violet", VIOLET), ("mint", MINT), ("amber", AMBER), ("red", RED)] {
            let ratio = contrast(text, ground);
            assert!(ratio >= 4.5, "{name} on {ground:?}: {ratio:.2}");
        }
    }
}
