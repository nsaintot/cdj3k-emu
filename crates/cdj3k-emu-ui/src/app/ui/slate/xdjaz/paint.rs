//! Drawing helpers shared by the XDJ-AZ's sections: drawing units on the
//! screen, the panel's colours, and the printed legends, rules and tags.

use egui::{Color32, FontFamily, FontId, Pos2, Rect, Stroke};

use super::keys::x3;
use super::layout::{Spot, K};
use super::legends::Legend;
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::{UiScale, COL_BLACK, COL_BTN_OUTLINED_WHITE, COL_BTN_TEXT, COL_SILVER};
use cdj3k_emu_platform::fonts::NIMBUS_SANS_BOLD;

/// The outlines of the cabinet, the panels and the controls. The cabinet and
/// panels show the slate's background, as on the other players' slates.
pub(super) const LINE: Color32 = COL_SILVER;
/// The slate's background, which fills the unit's outline. The housing and
/// the browse pod are filled with it to cover the outlines behind them.
pub(super) const BACKGROUND: Color32 = COL_BLACK;
/// The window round the unit's outline, darker than the unit.
pub(super) const SURROUND: Color32 = Color32::from_rgb(10, 10, 13);
/// Legends and scales printed on the panel.
pub(super) const PRINT: Color32 = COL_BTN_TEXT;

/// Line widths, in drawing units: the cabinet's outline, the panels' edges
/// and the printed rules, and the fine lines inside a control.
pub(super) const OUTLINE: f32 = 2.4;
pub(super) const RULE: f32 = 1.6;
pub(super) const FINE: f32 = 1.0;
/// The heavier printed rules, such as the MIC and MASTER headings and the
/// rules over and under the pads.
pub(super) const HEAVY_RULE: f32 = 3.0;

/// The ink height of a digit, as a share of the font size.
pub(super) const DIGIT_HEIGHT: f32 = 0.70;

/// Glyphs the bold face lacks. The regular face falls back to the symbol
/// fonts for them.
const NOT_IN_BOLD: [char; 5] = ['◀', '▶', '⚙', 'ǀ', '⏸'];

/// The bold face the panel's legends are printed in.
pub(super) fn bold_family() -> FontFamily {
    FontFamily::Name(NIMBUS_SANS_BOLD.into())
}

/// The face for `text`: bold, or regular when the bold face lacks one of its
/// glyphs, such as the ◀ of BEAT ◀.
pub(super) fn legend_family(text: &str) -> FontFamily {
    if text.chars().any(|c| NOT_IN_BOLD.contains(&c)) {
        FontFamily::Proportional
    } else {
        bold_family()
    }
}

/// A point given in drawing units, on the screen.
pub(super) fn pt(layout: &UiScale, x: f32, y: f32) -> Pos2 {
    layout.sp(x * K, y * K)
}

/// A length given in drawing units, on the screen.
pub(super) fn len(layout: &UiScale, d: f32) -> f32 {
    layout.sc(d * K)
}

/// A spot's outline on the screen, moved `dx` drawing units right.
pub(super) fn rect(layout: &UiScale, spot: Spot, dx: f32) -> Rect {
    let r = Spot::new(spot.x + dx, spot.y, spot.w, spot.h).rect();
    layout.sr(r.left(), r.top(), r.width(), r.height())
}

/// The box with edges `[left, top, right, bottom]`, in drawing units, on the
/// screen, moved `dx` units right.
pub(super) fn ink_rect(layout: &UiScale, [left, top, right, bottom]: [f32; 4], dx: f32) -> Rect {
    Rect::from_min_max(pt(layout, left + dx, top), pt(layout, right + dx, bottom))
}

/// A stroke `width` drawing units wide.
pub(super) fn stroke(layout: &UiScale, width: f32, colour: Color32) -> Stroke {
    Stroke::new(len(layout, width), colour)
}

/// A horizontal line at `y` from `x0` to `x1`, in drawing units.
pub(super) fn hline(
    list: &mut ShapeList,
    layout: &UiScale,
    y: f32,
    [x0, x1]: [f32; 2],
    width: f32,
) {
    list.line_segment(
        [pt(layout, x0, y), pt(layout, x1, y)],
        stroke(layout, width, LINE),
    );
}

/// A vertical line at `x` from `y0` to `y1`, in drawing units.
pub(super) fn vline(
    list: &mut ShapeList,
    layout: &UiScale,
    x: f32,
    [y0, y1]: [f32; 2],
    width: f32,
) {
    list.line_segment(
        [pt(layout, x, y0), pt(layout, x, y1)],
        stroke(layout, width, LINE),
    );
}

/// The rounding of a printed tag, in CDJ-3000X reference units, and its
/// legend's font size as a share of the tag's height.
const TAG_ROUNDING: f32 = 8.0;
const TAG_FONT: f32 = 0.78;

/// Each legend fitted to its ink box, moved `dx` drawing units right.
pub(super) fn collect_legends(
    list: &mut ShapeList,
    ctx: &egui::Context,
    layout: &UiScale,
    legends: &[Legend],
    dx: f32,
) {
    for legend in legends {
        let ink = ink_rect(layout, legend.ink, dx);
        list.text_in_ink_box(ctx, ink, legend.text, legend_family(legend.text), PRINT);
    }
}

/// Each printed bar or dot, moved `dx` drawing units right.
pub(super) fn collect_marks(list: &mut ShapeList, layout: &UiScale, marks: &[[f32; 4]], dx: f32) {
    for mark in marks {
        list.rect_filled(ink_rect(layout, *mark, dx), 0.0, PRINT);
    }
}

/// A legend in a box printed on the panel. A filled box is the CDJ-3000X's
/// white tag with a black legend, such as IN ADJUST.
pub(super) fn collect_tag(
    list: &mut ShapeList,
    ctx: &egui::Context,
    layout: &UiScale,
    spot: Spot,
    dx: f32,
    text: &str,
    filled: bool,
) {
    let r = rect(layout, spot, dx);
    let rounding = x3(layout, TAG_ROUNDING);
    let ink = if filled {
        list.rect_filled(r, rounding, COL_BTN_OUTLINED_WHITE);
        COL_BLACK
    } else {
        list.rect_stroke(r, rounding, stroke(layout, FINE, PRINT));
        PRINT
    };
    list.text_centered_ink(
        ctx,
        r.center(),
        text,
        FontId::new(r.height() * TAG_FONT, legend_family(text)),
        ink,
    );
}
