//! How the F10 menu looks: the layout (in the scene's logical units, the
//! one the mouse is tested against too) and its drawing.

use rez_gpu::overlay::scene::{Align, Area, Paint, Part, Rgb, Scene, Weight, area};
use rez_gpu::overlay::neon;

pub(super) const WIDTH: f32 = 1240.0;
pub(super) const HEIGHT: f32 = 800.0;
/// Rows shown at once; the list scrolls past them.
pub(super) const VISIBLE: usize = 9;
const HEADER: f32 = 166.0;
const CATEGORY_PITCH: f32 = 119.0;
const ROW_AT: f32 = 228.0;
const ROW_PITCH: f32 = 56.0;
const ROW_H: f32 = 51.0;
const ROW_X: f32 = 24.0;
const ROW_W: f32 = 864.0;
/// The value's control: the left arrow, the value's middle, the right arrow.
const ARROW_LEFT: f32 = 500.0;
const VALUE: f32 = 680.0;
const QUALITY_LEFT: f32 = 603.0;
const QUALITY_STEP: f32 = 38.0;
pub(super) const ARROW_RIGHT: f32 = 780.0;
pub(super) const ARROW_W: f32 = 80.0;
/// A slider's track and its reset button.
pub(super) const TRACK_START: f32 = 591.0;
pub(super) const TRACK_END: f32 = 762.0;
pub(super) const RESET_START: f32 = 783.0;
pub(super) const RESET_END: f32 = 856.0;
const RESET_SETTING: Area = area(912.0, 713.0, 304.0, 29.0);
const CLOSE: Area = area(1190.0, 26.0, 34.0, 34.0);

/// A badge's words and colour: how the row's change is applied.
pub(super) type Badge = (&'static str, Rgb);

#[derive(Default)]
pub(super) struct RowView {
    pub label: String,
    pub value: String,
    pub badge: Option<Badge>,
    /// The value can be stepped with the arrows.
    pub arrows: bool,
    pub neighbors: Option<[String; 2]>,
    pub quality: Option<usize>,
    pub modified: bool,
    /// The value is being chosen.
    pub editing: bool,
    /// A slider row: where its mark is, 0 to 1.
    pub slider: Option<f32>,
    /// The value is fixed, or not used now.
    pub quiet: bool,
}

#[derive(Default)]
pub(super) struct View {
    /// What the header says under the wordmark.
    pub subtitle: String,
    pub gpu_busy: Option<f32>,
    pub rendered_fps: Option<f32>,
    pub can_reset: bool,
    pub highlight: f32,
    pub vram: Option<[u64; 2]>,
    pub pose_age_ms: Option<f32>,
    pub comparison: Option<[String; 2]>,
    pub pixel_areas: Option<[u64; 2]>,
    pub requirements: Option<String>,
    /// The frame's way this run: render size, upscaler, output size.
    pub chain: Vec<(String, Rgb)>,
    /// "Restart needed", while a saved choice waits for one.
    pub pending: Option<String>,
    /// The categories: name and whether it is the shown one.
    pub categories: Vec<(&'static str, bool)>,
    pub title: &'static str,
    pub about_title: &'static str,
    pub rows: Vec<RowView>,
    /// The first row shown, the selected one and how many there are.
    pub first: usize,
    pub selected: usize,
    pub total: usize,
    /// The selected row's name, description, when it applies, and the
    /// status or note.
    pub name: String,
    pub about: String,
    pub effect: (String, Rgb),
    pub status: (String, Rgb),
    /// Key or button, and what it does.
    pub hints: Vec<(&'static str, &'static str)>,
}

/// What of a row was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spot {
    Previous,
    Next,
    Body,
    Quality(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hit {
    Close,
    ResetSetting,
    /// The nth category shown.
    Category(usize),
    /// The nth row shown.
    Row(usize, Spot),
}

fn inside(a: Area, [x, y]: [f32; 2]) -> bool {
    x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h
}

fn category_area(i: usize) -> Area {
    area(24.0 + CATEGORY_PITCH * i as f32, 75.0, CATEGORY_PITCH - 6.0, 34.0)
}

fn row_area(slot: usize) -> Area {
    area(ROW_X, ROW_AT + ROW_PITCH * slot as f32, ROW_W, ROW_H)
}

/// The vertical middle of row `slot`.
pub(super) fn row_middle(slot: usize) -> f32 {
    row_area(slot).y + ROW_H / 2.0
}

pub(super) fn hit(point: [f32; 2], categories: usize, rows: usize) -> Option<Hit> {
    if inside(CLOSE, point) {
        return Some(Hit::Close);
    }
    if inside(RESET_SETTING, point) {
        return Some(Hit::ResetSetting);
    }
    if let Some(i) = (0..categories).find(|&i| inside(category_area(i), point)) {
        return Some(Hit::Category(i));
    }
    let slot = (0..rows).find(|&i| inside(row_area(i), point))?;
    let x = point[0];
    let spot = if (ARROW_LEFT..ARROW_LEFT + ARROW_W).contains(&x) {
        Spot::Previous
    } else if (ARROW_RIGHT..ARROW_RIGHT + ARROW_W).contains(&x) {
        Spot::Next
    } else {
        Spot::Body
    };
    Some(Hit::Row(slot, spot))
}

pub(super) fn quality_hit(slot: usize, [x, y]: [f32; 2]) -> Option<usize> {
    let middle = row_middle(slot);
    if !(middle + 4.0..middle + 21.0).contains(&y) {
        return None;
    }
    let at = ((x - QUALITY_LEFT) / QUALITY_STEP).round();
    (x >= QUALITY_LEFT - 13.0 && x <= QUALITY_LEFT + 4.0 * QUALITY_STEP + 13.0)
        .then_some(at.clamp(0.0, 4.0) as usize)
}

fn wordmark(s: &mut Scene, subtitle: &str) {
    s.brand_mark(24.0, 14.0, 37.0);
    s.flow(69.0, 33.0, Align::Left, 12.0, vec![
        Part::Text { text: "ReZ".into(), size: 33.0, weight: Weight::Wordmark, colour: neon::IVORY, spacing: -0.9 },
        Part::Chip { text: "F10".into(), size: 14.0, colour: neon::PINK },
    ]);
    s.text(26.0, 64.0, subtitle, 14.0, Weight::Semibold, neon::DIM, Align::Left);
}

fn header(s: &mut Scene, v: &View) {
    s.rect(area(0.0, 0.0, WIDTH, HEADER), 0.0, Paint::Horizontal(neon::CARD_LIFT, neon::GROUND_TOP));
    s.rect(area(0.0, 0.0, WIDTH, 1.0), 0.0, Paint::Horizontal(neon::GOLD, neon::GROUND_TOP));
    s.rect(area(20.0, 117.0, WIDTH - 40.0, 1.0), 0.0, Paint::Solid(neon::LINE));
    s.rect(area(0.0, HEADER - 1.0, WIDTH, 1.0), 0.0, Paint::Solid(neon::LINE));
    wordmark(s, &v.subtitle);
    let mut parts = Vec::new();
    for (i, (text, colour)) in v.chain.iter().enumerate() {
        if i > 0 {
            parts.push(Part::Text { text: "\u{2192}".into(), size: 16.0, weight: Weight::Regular, colour: neon::DIM, spacing: 0.0 });
        }
        parts.push(Part::Chip { text: text.clone(), size: 14.0, colour: *colour });
    }
    s.flow(1172.0, 30.0, Align::Right, 8.0, parts);
    if let Some(pending) = &v.pending {
        s.flow(1172.0, 62.0, Align::Right, 0.0, vec![Part::Chip { text: pending.clone(), size: 13.0, colour: neon::AMBER }]);
    }
    let gib = (1u64 << 30) as f64;
    let metrics = [
        ("GPU LOAD", v.gpu_busy.map_or_else(|| "—".into(), |n| format!("{n:.0}%")), v.gpu_busy.map(|n| n / 100.0)),
        ("DEDICATED VRAM", v.vram.map_or_else(|| "—".into(), |[used, budget]| format!("{:.1} / {:.1} GB", used as f64 / gib, budget as f64 / gib)),
            v.vram.and_then(|[used, budget]| (budget != 0).then(|| used as f32 / budget as f32))),
        if let Some(age) = v.pose_age_ms { ("FRAME WARP POSE AGE", format!("{age:.1} ms"), None) }
        else { ("INPUT LATENCY", "Unmeasured".into(), None) },
    ];
    for (i, (label, value, fill)) in metrics.into_iter().enumerate() {
        let x = 26.0 + i as f32 * 285.0;
        s.text(x, 131.0, label, 11.0, Weight::Semibold, neon::DIM, Align::Left);
        s.text(x, 150.0, value, 17.0, Weight::Mono, neon::IVORY, Align::Left);
        if let Some(fill) = fill {
            s.rect(area(x + 153.0, 148.0, 110.0, 4.0), 2.0, Paint::Solid(neon::LINE));
            s.rect(area(x + 153.0, 148.0, 110.0 * fill.clamp(0.0, 1.0), 4.0), 2.0,
                Paint::Solid(if i == 1 || fill >= 0.95 { neon::AMBER } else { neon::CYAN }));
        }
    }
    if let Some(rate) = v.rendered_fps {
        s.text(1214.0, 131.0, "CURRENT SESSION", 11.0, Weight::Bold, neon::DIM, Align::Right);
        s.text(1214.0, 151.0, format!("{rate:.0} FPS"), 22.0, Weight::Mono, neon::IVORY, Align::Right);
    } else {
        s.text(1214.0, 150.0, "Current session", 13.0, Weight::Semibold, neon::DIM, Align::Right);
    }
    s.rect(CLOSE, 8.0, Paint::Solid(neon::CARD));
    s.border(CLOSE, 8.0, neon::LINE, 1.0);
    s.text(CLOSE.x + CLOSE.w / 2.0, CLOSE.y + CLOSE.h / 2.0 - 2.0, "\u{00D7}", 24.0, Weight::Regular, neon::TEXT, Align::Center);
}

fn categories(s: &mut Scene, v: &View) {
    for (i, &(name, active)) in v.categories.iter().enumerate() {
        let a = category_area(i);
        if active {
            s.rect(a, 6.0, Paint::Horizontal(neon::PINK, neon::MAGENTA));
            s.rect(area(a.x + 8.0, a.y + a.h + 3.0, (a.w - 16.0) * (0.4 + 0.6 * v.highlight), 2.0),
                1.0, Paint::Solid(neon::AMBER));
        }
        let (weight, colour) = if active { (Weight::Bold, neon::GROUND) } else { (Weight::Semibold, neon::TEXT) };
        s.text_max(a.x + 8.0, a.y + a.h / 2.0, name, 13.0, weight, colour, a.w - 14.0);
    }
}

fn row(s: &mut Scene, slot: usize, r: &RowView, selected: bool) {
    let a = row_area(slot);
    let middle = a.y + a.h / 2.0;
    if selected {
        s.rect(a, 10.0, Paint::Horizontal(neon::CARD_LIFT, neon::CARD));
        s.border(a, 10.0, if r.editing { neon::GOLD } else { neon::PINK }, 0.8);
        s.rect(area(a.x, a.y + 9.0, 4.0, a.h - 18.0), 2.0, Paint::Solid(neon::PINK));
    } else {
        s.rect(area(a.x + 14.0, a.y + a.h + 2.0, a.w - 28.0, 1.0), 0.0,
            Paint::Horizontal(neon::LINE, neon::GROUND));
    }
    if r.modified {
        s.rect(area(a.x + 8.0, middle - 11.0, 5.0, 5.0), 2.5, Paint::Solid(neon::AMBER));
    }
    let (weight, colour) = if selected { (Weight::Bold, neon::IVORY) } else { (Weight::Semibold, neon::TEXT) };
    s.text_max(a.x + 21.0, middle - if r.badge.is_some() { 10.0 } else { 0.0 }, r.label.as_str(), 17.0, weight, colour, ARROW_LEFT - a.x - 30.0);
    let value_colour = if r.editing {
        neon::GOLD
    } else if r.quiet {
        neon::DIM
    } else {
        neon::IVORY
    };
    if let Some(mark) = r.slider {
        s.text(TRACK_START - 20.0, middle, r.value.as_str(), 17.0, Weight::Bold, value_colour, Align::Right);
        let track = area(TRACK_START, middle - 3.0, TRACK_END - TRACK_START, 6.0);
        s.rect(track, 3.0, Paint::Solid(neon::LINE));
        for tick in 0..=8 {
            let x = TRACK_START + (TRACK_END - TRACK_START) * tick as f32 / 8.0;
            s.rect(area(x, middle + 8.0, 1.0, 4.0), 0.0, Paint::Solid(neon::DIM));
        }
        let x = TRACK_START + (TRACK_END - TRACK_START) * mark.clamp(0.0, 1.0);
        s.rect(area(track.x, track.y, x - track.x, track.h), 3.0, Paint::Horizontal(neon::PINK, neon::MAGENTA));
        let knob = area(x - 8.0, middle - 8.0, 16.0, 16.0);
        s.glow(knob, 8.0, 8.0, neon::CYAN, 0.5);
        s.rect(knob, 8.0, Paint::Solid(neon::IVORY));
        let reset = area(RESET_START, middle - 13.0, RESET_END - RESET_START, 26.0);
        s.border(reset, 13.0, neon::LINE, 1.0);
        s.text(reset.x + reset.w / 2.0, middle, "Reset", 13.0, Weight::Semibold, neon::TEXT, Align::Center);
    } else {
        let control = area(ARROW_LEFT, middle - 19.0, ARROW_RIGHT + ARROW_W - ARROW_LEFT, 38.0);
        s.rect(control, 5.0, Paint::Solid(neon::SIDE));
        s.border(control, 5.0, if r.editing { neon::GOLD } else { neon::LINE }, 1.0);
        if let Some(quality) = r.quality {
            s.rect(area(QUALITY_LEFT, middle + 9.0, QUALITY_STEP * 4.0, 1.0), 0.0, Paint::Solid(neon::LINE));
            for i in 0..5 {
                let x = QUALITY_LEFT + QUALITY_STEP * i as f32;
                let c = if i == quality { neon::GOLD } else { neon::DIM };
                let radius = if i == quality { 4.5 } else { 2.0 };
                s.rect(area(x - radius, middle + 9.0 - radius, 2.0 * radius, 2.0 * radius), radius, Paint::Solid(c));
            }
        }
        if r.arrows {
            let arrow = if selected { neon::PINK } else { neon::DIM };
            for (i, (x, glyph)) in [(ARROW_LEFT, "‹"), (ARROW_RIGHT, "›")].into_iter().enumerate() {
                let line = if i == 0 { x + ARROW_W } else { x };
                s.rect(area(line, control.y + 4.0, 1.0, control.h - 8.0), 0.0, Paint::Solid(neon::LINE));
                if let Some(neighbors) = &r.neighbors {
                    s.items.push(rez_gpu::overlay::scene::Item::Text {
                        x: x + ARROW_W / 2.0, y: middle, text: neighbors[i].clone(), size: 12.0,
                        weight: Weight::Semibold, colour: arrow, align: Align::Center, max: ARROW_W - 9.0,
                    });
                } else {
                    s.text(x + ARROW_W / 2.0, middle - 2.0, glyph, 22.0, Weight::Bold, arrow, Align::Center);
                }
            }
        }
        s.items.push(rez_gpu::overlay::scene::Item::Text {
            x: VALUE,
            y: middle - if r.quality.is_some() { 8.0 } else { 0.0 },
            text: r.value.clone(),
            size: 16.0,
            weight: if r.value.bytes().any(|b| b.is_ascii_digit()) { Weight::Mono } else { Weight::Semibold },
            colour: value_colour,
            align: Align::Center,
            max: ARROW_RIGHT - ARROW_LEFT - ARROW_W - 8.0,
        });
    }
    if let Some((text, colour)) = r.badge {
        s.text_max(a.x + 16.0, middle + 13.0, text, 12.0, Weight::Semibold, colour, ARROW_LEFT - a.x - 28.0);
    }
}

fn detail(s: &mut Scene, v: &View) {
    let a = area(912.0, ROW_AT, 304.0, 475.0);
    s.rect(a, 12.0, Paint::Vertical(neon::CARD_LIFT, neon::CARD));
    s.border(a, 12.0, neon::LINE, 1.0);
    let x = a.x + 20.0;
    let width = a.w - 40.0;
    s.items.push(rez_gpu::overlay::scene::Item::Paragraph {
        x, y: a.y + 38.0, width, pitch: 26.0, lines: 3,
        text: v.name.clone(), size: 20.0, colour: neon::GOLD,
    });
    if let Some([current, choice]) = &v.comparison {
        let gap = 8.0;
        let w = (width - gap) / 2.0;
        for (i, (label, value, colour)) in [
            ("THIS RUN", current, neon::CYAN), ("SELECTED", choice, neon::GOLD),
        ].into_iter().enumerate() {
            let col = x + i as f32 * (w + gap);
            let box_ = area(col, a.y + 92.0, w, 63.0);
            s.rect(box_, 6.0, Paint::Solid(neon::SIDE));
            s.border(box_, 6.0, neon::LINE, 1.0);
            s.text(col + 9.0, a.y + 106.0, label, 11.0, Weight::Bold, colour, Align::Left);
            s.items.push(rez_gpu::overlay::scene::Item::Paragraph {
                x: col + 9.0, y: a.y + 124.0, width: w - 18.0, pitch: 15.0, lines: 2,
                text: value.clone(), size: 13.0, colour: neon::IVORY,
            });
            if let Some(areas) = v.pixel_areas {
                let share = areas[i] as f32 / areas[0].max(areas[1]).max(1) as f32;
                s.rect(area(col + 9.0, a.y + 148.0, (w - 18.0) * share, 2.0), 1.0, Paint::Solid(colour));
            }
        }
    }
    for (at, pitch, lines, text, colour) in [
        (170.0, 20.0, 6, Some(&v.about), neon::TEXT),
        (296.0, 18.0, 3, v.requirements.as_ref(), neon::CYAN),
        (355.0, 18.0, 3, Some(&v.effect.0), v.effect.1),
        (415.0, 18.0, 3, Some(&v.status.0), v.status.1),
    ] {
        if let Some(text) = text {
            s.items.push(rez_gpu::overlay::scene::Item::Paragraph {
                x, y: a.y + at, width, pitch, lines, text: text.clone(), size: 14.0, colour,
            });
        }
    }
    if v.can_reset {
        s.rect(RESET_SETTING, 5.0, Paint::Solid(neon::CARD));
        s.border(RESET_SETTING, 5.0, neon::LINE, 1.0);
        s.text(RESET_SETTING.x + RESET_SETTING.w / 2.0, RESET_SETTING.y + RESET_SETTING.h / 2.0,
            "Restore game default", 13.0, Weight::Semibold, neon::TEXT, Align::Center);
    }
}

fn footer(s: &mut Scene, v: &View) {
    s.rect(area(0.0, 748.0, WIDTH, 52.0), 0.0, Paint::Solid(neon::SIDE));
    s.rect(area(0.0, 748.0, WIDTH, 1.0), 0.0, Paint::Solid(neon::LINE));
    let mut parts = Vec::new();
    for &(key, what) in &v.hints {
        parts.push(Part::Chip { text: key.into(), size: 12.0, colour: neon::CYAN });
        parts.push(Part::Text { text: what.into(), size: 14.0, weight: Weight::Regular, colour: neon::DIM, spacing: 0.0 });
        parts.push(Part::Gap(10.0));
    }
    s.flow(26.0, 773.0, Align::Left, 8.0, parts);
}

pub(super) fn draw(v: &View) -> Scene {
    let mut s = Scene::new(WIDTH, HEIGHT);
    s.rect(area(0.0, 0.0, WIDTH, HEIGHT), 0.0, Paint::Vertical(neon::GROUND_TOP, neon::GROUND));
    header(&mut s, v);
    categories(&mut s, v);
    s.text(ROW_X + 4.0, 186.0, v.title, 29.0, Weight::Display, neon::IVORY, Align::Left);
    s.text_max(ROW_X + 4.0, 210.0, v.about_title, 14.0, Weight::Regular, neon::DIM, ROW_W - 12.0);
    if v.total > 0 {
        s.text(ROW_X + ROW_W - 4.0, 186.0, format!("{} / {}", v.selected + 1, v.total), 14.0, Weight::Semibold, neon::DIM, Align::Right);
    }
    for (slot, r) in v.rows.iter().enumerate() {
        row(&mut s, slot, r, v.first + slot == v.selected);
    }
    if v.total > VISIBLE {
        let track = area(897.0, ROW_AT, 4.0, ROW_PITCH * VISIBLE as f32 - 5.0);
        s.rect(track, 2.0, Paint::Solid(neon::LINE));
        let part = VISIBLE as f32 / v.total as f32;
        let at = v.first as f32 / v.total as f32;
        s.rect(area(track.x, track.y + track.h * at, track.w, track.h * part), 2.0, Paint::Vertical(neon::PINK, neon::VIOLET));
    }
    detail(&mut s, v);
    footer(&mut s, v);
    s.border(area(0.0, 0.0, WIDTH, HEIGHT), 0.0, neon::LINE, 1.0);
    s
}


#[cfg(test)]
#[test]
fn quality_ticks_match_the_pointer_targets() {
    let slot = 2;
    let y = row_middle(slot);
    for i in 0..5 {
        assert_eq!(quality_hit(slot, [QUALITY_LEFT + i as f32 * QUALITY_STEP, y + 9.0]), Some(i));
    }
    assert_eq!(quality_hit(slot, [QUALITY_LEFT, y - 6.0]), None);
    assert_eq!(quality_hit(slot, [QUALITY_LEFT - 30.0, y + 9.0]), None);
}
