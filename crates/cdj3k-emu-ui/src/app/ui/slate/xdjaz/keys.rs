//! The key styles the XDJ-AZ shares with the CDJ-3000X. Each style
//! holds the CDJ-3000X slate's numbers, in that slate's reference units. A
//! key takes its place and outline from the drawing and its proportions,
//! strokes and colours from the style.

use egui::{Align2, Color32, FontId, Pos2, Rect};

use super::layout::{self, Spot, K};
use super::paint::{legend_family, len, pt, rect};
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::key_dims as dims;
use crate::app::ui::{
    collect_bordered_rect_section, paint_double_circle_ring_collect, DoubleBorderSpec, StrokeSpec,
    UiScale, COL_BLACK, COL_BTN, COL_BTN_TEXT, COL_DARK, COL_SILVER,
};

/// This slate's reference units per CDJ-3000X reference unit. The jog wheel
/// is the same part on both units: 2140 reference units on the CDJ-3000X
/// slate and [`layout::JOG`] here.
pub(super) const X3: f32 = layout::JOG.w * K / 2140.0;

/// A length in CDJ-3000X reference units, on the screen.
pub(super) fn x3(layout: &UiScale, v: f32) -> f32 {
    layout.sc(v * X3)
}

/// A round key: the face's radius, the stroke on the face's edge, the gap
/// outside that stroke, the outer stroke, and the legend's size.
#[derive(Clone, Copy)]
pub(super) struct RoundKey {
    pub(super) face: f32,
    pub(super) inner: (f32, Color32),
    pub(super) gap: f32,
    pub(super) outer: (f32, Color32),
    pub(super) font: f32,
}

/// A round key on the screen.
pub(super) struct PlacedRound {
    pub(super) centre: Pos2,
    pub(super) radius: f32,
    pub(super) border: DoubleBorderSpec,
    pub(super) font: f32,
}

impl RoundKey {
    /// The key at `spot`, moved `dx` drawing units right, scaled so that
    /// its outer stroke ends on the spot's outline.
    pub(super) fn place(&self, layout: &UiScale, spot: Spot, dx: f32) -> PlacedRound {
        let extent = self.face + self.inner.0 * 0.5 + self.gap + self.outer.0;
        let s = len(layout, spot.w * 0.5) / extent;
        PlacedRound {
            centre: pt(layout, spot.x + dx, spot.y),
            radius: self.face * s,
            border: DoubleBorderSpec::from_strokes_with_gap(
                StrokeSpec {
                    width: self.inner.0 * s,
                    color: self.inner.1,
                },
                StrokeSpec {
                    width: self.outer.0 * s,
                    color: self.outer.1,
                },
                self.gap * s,
            ),
            font: self.font * s,
        }
    }

    /// The same key with its inner stroke in `colour`, for a lamp ring.
    pub(super) const fn with_inner(self, colour: Color32) -> Self {
        RoundKey {
            inner: (self.inner.0, colour),
            ..self
        }
    }
}

/// IN/CUE and OUT. The inner stroke is the lamp ring.
pub(super) const LOOP_KEY: RoundKey = RoundKey {
    face: dims::LOOP_R,
    inner: (dims::LOOP_LAMP_STROKE, COL_DARK),
    gap: dims::LOOP_LAMP_GAP,
    outer: (4.0, COL_SILVER),
    font: 0.0,
};
/// RELOOP/EXIT, whose legend is its lamp.
pub(super) const RELOOP_KEY: RoundKey = RoundKey {
    face: dims::RELOOP_R,
    inner: (8.0, COL_DARK),
    gap: 0.0,
    outer: (4.0, COL_SILVER),
    font: 150.0,
};
/// The BEAT LOOP keys, 4 and 8.
pub(super) const BEAT_LOOP_KEY: RoundKey = RoundKey {
    face: dims::BEAT_LOOP_R,
    inner: (dims::BEAT_LOOP_INNER, COL_DARK),
    gap: 0.0,
    outer: (dims::BEAT_LOOP_OUTER, COL_SILVER),
    font: dims::BEAT_LOOP_FONT,
};
/// TRACK SEARCH and SEARCH.
pub(super) const SEARCH_KEY: RoundKey = RoundKey {
    face: dims::SEARCH_R,
    inner: (8.0, COL_SILVER),
    gap: 5.0,
    outer: (4.0, COL_SILVER),
    font: 34.0,
};
/// CUE and PLAY/PAUSE. The inner stroke is the lamp rim.
pub(super) const TRANSPORT_KEY: RoundKey = RoundKey {
    face: dims::TRANSPORT_R,
    inner: (dims::TRANSPORT_INNER, COL_BTN),
    gap: dims::TRANSPORT_GAP,
    outer: (dims::TRANSPORT_OUTER, COL_SILVER),
    font: dims::CUE_FONT,
};
/// CUE/LOOP CALL.
pub(super) const CALL_KEY: RoundKey = RoundKey {
    face: dims::CALL_R,
    inner: (8.0, COL_SILVER),
    gap: 5.0,
    outer: (4.0, COL_BTN),
    font: 34.0,
};
pub(super) const DELETE_KEY: RoundKey = RoundKey {
    face: dims::DELETE_R,
    inner: (8.0, COL_SILVER),
    gap: 20.0,
    outer: (4.0, COL_BTN),
    font: 34.0,
};
/// MEMORY, and the small round keys without a lamp.
pub(super) const MEMORY_KEY: RoundKey = RoundKey {
    face: dims::MEMORY_R,
    inner: (8.0, COL_SILVER),
    gap: 5.0,
    outer: (4.0, COL_BTN),
    font: 34.0,
};
pub(super) const TEMPO_RANGE_KEY: RoundKey = RoundKey {
    face: dims::TEMPO_RANGE_R,
    inner: (dims::TEMPO_RANGE_INNER, COL_DARK),
    gap: 5.0,
    outer: (dims::TEMPO_RANGE_OUTER, COL_SILVER),
    font: 32.0,
};
/// MASTER TEMPO, and the small round keys whose lamp is a dot on the face.
pub(super) const LAMP_KEY: RoundKey = RoundKey {
    face: dims::MASTER_TEMPO_R,
    inner: (dims::MASTER_TEMPO_INNER, COL_BTN),
    gap: 5.0,
    outer: (dims::MASTER_TEMPO_OUTER, COL_SILVER),
    font: dims::MASTER_TEMPO_FONT,
};
pub(super) const TEMPO_RESET_KEY: RoundKey = RoundKey {
    face: dims::TEMPO_RESET_R,
    inner: (dims::TEMPO_RESET_INNER, COL_SILVER),
    gap: dims::TEMPO_RESET_GAP,
    outer: (dims::TEMPO_RESET_OUTER, COL_SILVER),
    font: 0.0,
};

/// The legend of a key whose lamp is a dot on its face.
pub(super) const LAMP_DOT: &str = "•";

/// A rectangular key: the stroke on its edge, the gap outside that stroke
/// (`None` for the toolkit's default gap), the outer stroke, its fill, its
/// legend's colour, and its legend's size for a key [`RectKey::width`] wide.
#[derive(Clone, Copy)]
pub(super) struct RectKey {
    pub(super) inner: (f32, Color32),
    pub(super) gap: Option<f32>,
    pub(super) outer: (f32, Color32),
    pub(super) fill: Option<Color32>,
    pub(super) text: Color32,
    pub(super) font: f32,
    pub(super) width: f32,
}

/// A rectangular key on the screen.
pub(super) struct PlacedRect {
    pub(super) rect: Rect,
    pub(super) border: DoubleBorderSpec,
    pub(super) font: f32,
}

impl RectKey {
    /// The key at `spot`, moved `dx` drawing units right, inset so that its
    /// outer stroke ends on the spot's outline. A key narrower than the
    /// style's takes a smaller legend.
    pub(super) fn place(&self, layout: &UiScale, spot: Spot, dx: f32) -> PlacedRect {
        let inner = StrokeSpec {
            width: x3(layout, self.inner.0),
            color: self.inner.1,
        };
        let outer = StrokeSpec {
            width: x3(layout, self.outer.0),
            color: self.outer.1,
        };
        let border = match self.gap {
            Some(gap) => DoubleBorderSpec::from_strokes_with_gap(inner, outer, x3(layout, gap)),
            None => DoubleBorderSpec::from_strokes(inner, outer),
        };
        let edge = x3(layout, self.inner.0 * 0.5 + self.outer.0) + border.gap;
        let narrow = (spot.w * K / (self.width * X3)).min(1.0);
        PlacedRect {
            rect: rect(layout, spot, dx).shrink(edge),
            border,
            font: x3(layout, self.font) * narrow,
        }
    }
}

/// BEAT JUMP.
pub(super) const JUMP_KEY: RectKey = RectKey {
    inner: (dims::BEAT_JUMP_INNER, COL_BLACK),
    gap: Some(2.0),
    outer: (dims::BEAT_JUMP_OUTER, COL_SILVER),
    fill: Some(COL_BLACK),
    text: COL_SILVER,
    font: dims::BEAT_JUMP_FONT,
    width: dims::BEAT_JUMP_W,
};
/// BEAT SYNC, MASTER, KEY SYNC and JOG MODE, and the deck's other
/// rectangular keys.
pub(super) const SYNC_KEY: RectKey = RectKey {
    inner: (1.0, COL_DARK),
    gap: Some(2.0),
    outer: (2.0, COL_SILVER),
    fill: None,
    text: COL_BTN_TEXT,
    font: dims::SYNC_FONT,
    width: dims::SYNC_W,
};
/// The keys along the top of the screen.
pub(super) const NAV_KEY: RectKey = RectKey {
    inner: (2.0, COL_SILVER),
    gap: None,
    outer: (1.0, COL_BLACK),
    fill: Some(COL_BLACK),
    text: COL_BTN_TEXT,
    font: 32.0,
    width: dims::NAV_KEY_W,
};
/// The pad mode keys, which have the hot cue keys' border.
pub(super) const HOT_CUE_KEY: RectKey = RectKey {
    inner: (dims::HOT_CUE_INNER, COL_BLACK),
    gap: Some(2.0),
    outer: (dims::HOT_CUE_OUTER, COL_SILVER),
    fill: Some(COL_BLACK),
    text: COL_BTN_TEXT,
    font: dims::HOT_CUE_FONT,
    width: dims::HOT_CUE_W,
};

/// The size of a word on a round key, such as ON or TAP, in CDJ-3000X
/// reference units. A one-character legend, such as an arrow, takes the
/// style's size.
const WORD_FONT: f32 = 30.0;

/// A round key that is only drawn, with its legend.
#[allow(clippy::too_many_arguments)]
pub(super) fn collect_round(
    list: &mut ShapeList,
    ctx: &egui::Context,
    layout: &UiScale,
    style: RoundKey,
    spot: Spot,
    dx: f32,
    fill: Color32,
    legend: &str,
) {
    let key = style.place(layout, spot, dx);
    let font = if legend.chars().count() > 1 {
        x3(layout, WORD_FONT)
    } else {
        key.font
    };
    collect_round_key(list, ctx, &key, fill, legend, font, COL_BTN_TEXT);
}

/// A round key's face, border and legend.
pub(super) fn collect_round_key(
    list: &mut ShapeList,
    ctx: &egui::Context,
    key: &PlacedRound,
    fill: Color32,
    legend: &str,
    font: f32,
    colour: Color32,
) {
    list.circle_filled(key.centre, key.radius, fill);
    paint_double_circle_ring_collect(list, key.centre, key.radius, key.border);
    collect_legend(list, ctx, key.centre, legend, font, colour);
}

/// A key's legend centred on `centre`. A single character, such as a deck
/// number, is centred on its ink.
pub(super) fn collect_legend(
    list: &mut ShapeList,
    ctx: &egui::Context,
    centre: Pos2,
    legend: &str,
    size: f32,
    colour: Color32,
) {
    let font = FontId::new(size, legend_family(legend));
    match legend.chars().count() {
        0 => {}
        1 => list.text_centered_ink(ctx, centre, legend, font, colour),
        _ => list.text(ctx, centre, Align2::CENTER_CENTER, legend, font, colour),
    }
}

/// A rectangular key that is only drawn, with its legend.
pub(super) fn collect_rect(
    list: &mut ShapeList,
    ctx: &egui::Context,
    layout: &UiScale,
    style: RectKey,
    spot: Spot,
    dx: f32,
    legend: &str,
) {
    let key = style.place(layout, spot, dx);
    // A rectangular key's corners are rounded by 15% of its height.
    let rounding = (key.rect.height() * 0.15).max(1.0);
    collect_bordered_rect_section(
        list,
        key.rect,
        Some(rounding),
        Some(style.fill.unwrap_or(COL_BTN)),
        key.border,
    );
    collect_legend(list, ctx, key.rect.center(), legend, key.font, style.text);
}

/// A frame round a group of keys, in CDJ-3000X reference units: its rounding
/// and its inner and outer strokes.
const FRAME_ROUNDING: f32 = 25.0;
const FRAME_INNER: f32 = 3.0;
const FRAME_OUTER: f32 = 2.0;

/// A frame round a group of keys, such as INST DOUBLES.
pub(super) fn collect_frame(list: &mut ShapeList, layout: &UiScale, r: Rect) {
    collect_bordered_rect_section(
        list,
        r,
        Some(x3(layout, FRAME_ROUNDING)),
        Some(COL_BLACK),
        DoubleBorderSpec::from_strokes(
            StrokeSpec {
                width: x3(layout, FRAME_INNER),
                color: COL_SILVER,
            },
            StrokeSpec {
                width: x3(layout, FRAME_OUTER),
                color: COL_SILVER,
            },
        ),
    );
}

/// The tempo fader's cap, in CDJ-3000X reference units: its rounding, the
/// band's share of its height, and the line's width.
pub(super) const CAP_ROUNDING: f32 = 2.0;
pub(super) const CAP_BAND: f32 = 0.5;
pub(super) const CAP_LINE: f32 = 10.0;
