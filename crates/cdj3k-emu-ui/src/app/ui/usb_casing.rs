//! The USB-A slot shared by the CDJ-3000X and XDJ-AZ slates: the casing, the
//! port housing round the receptacle, and the USB-A receptacle with its
//! tongue. Lengths are in CDJ-3000X reference units; each function takes the
//! caller's scale `u`, which turns them into screen lengths.

use egui::epaint::CornerRadiusF32;
use egui::{Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::{
    collect_bordered_rect_section, DoubleBorderSpec, StrokeSpec, COL_BLACK, COL_BTN_HOT,
    COL_BTN_TEXT, COL_DARK, COL_SILVER,
};

/// The casing's width and height.
pub(in crate::app) const CASING: f32 = 200.0;
/// Only the casing's bottom corners are rounded.
pub(in crate::app) const CASING_BOTTOM_R: f32 = 12.0;
/// The casing's border: a black inner stroke on the casing's edge, and a
/// thicker grey outer stroke whose centre line runs `CASING_GAP` outside it.
pub(in crate::app) const CASING_INNER: f32 = 3.0;
pub(in crate::app) const CASING_OUTER: f32 = 6.0;
pub(in crate::app) const CASING_GAP: f32 = 2.0;
/// The line widths of the port housing, the opened trap round the
/// receptacle: its sides, and its top edge, which is the trap's handle.
const HOUSING_SIDE: f32 = 3.0;
const HOUSING_TOP: f32 = 9.0;
/// The receptacle: its size, its offset from the casing's centre, its rounding
/// and its double border.
const PORT_W: f32 = 104.0;
const PORT_H: f32 = 42.0;
const PORT_DY: f32 = -26.0;
const PORT_ROUNDING: f32 = 2.0;
const PORT_INNER: f32 = 2.5;
const PORT_OUTER: f32 = 5.0;
const PORT_GAP: f32 = 3.0;
/// The receptacle's cavity starts this far inside its inner stroke.
const CAVITY_INSET: f32 = 3.0;
/// The tongue inside the receptacle: its width as a share of the cavity's,
/// its height, its inset from the cavity's top, its rounding and its outline.
const TONGUE_W_FRAC: f32 = 0.88;
const TONGUE_H: f32 = 10.0;
const TONGUE_TOP_PAD: f32 = 6.0;
const TONGUE_ROUNDING: f32 = 2.0;
const TONGUE_OUTLINE: f32 = 1.5;
/// The tongue's height is at most this share of the cavity's.
const TONGUE_MAX_H_FRAC: f32 = 0.45;
/// The tongue's outline is the dark grey at this brightness.
const TONGUE_OUTLINE_SHADE: f32 = 0.65;

/// Rounding on the bottom corners only.
fn bottom(r: f32) -> CornerRadiusF32 {
    CornerRadiusF32 {
        nw: 0.0,
        ne: 0.0,
        sw: r,
        se: r,
    }
}

/// The casing's dark fill and its two border strokes. `casing` is the line
/// the inner stroke is centred on.
pub(in crate::app) fn collect_casing(list: &mut ShapeList, casing: Rect, u: &impl Fn(f32) -> f32) {
    let gap = u(CASING_GAP);
    let rounding = u(CASING_BOTTOM_R);
    list.add(Shape::rect_filled(casing, bottom(rounding), COL_DARK));
    list.add(Shape::rect_stroke(
        casing.expand(gap),
        bottom(rounding + gap),
        Stroke::new(u(CASING_OUTER), COL_SILVER),
        StrokeKind::Middle,
    ));
    list.add(Shape::rect_stroke(
        casing,
        bottom(rounding),
        Stroke::new(u(CASING_INNER), COL_BLACK),
        StrokeKind::Middle,
    ));
}

/// The receptacle of the casing centred on `centre`.
pub(in crate::app) fn port_rect(centre: Pos2, u: &impl Fn(f32) -> f32) -> Rect {
    Rect::from_center_size(
        centre + Vec2::new(0.0, u(PORT_DY)),
        Vec2::new(u(PORT_W), u(PORT_H)),
    )
}

/// The port housing under the receptacle `port`. Three of its edges run to
/// the casing's inner border, and its bottom edge sits as far below the
/// receptacle as its top edge sits above it.
pub(in crate::app) fn collect_port_housing(
    list: &mut ShapeList,
    casing: Rect,
    port: Rect,
    u: &impl Fn(f32) -> f32,
) {
    let inset = u(CASING_INNER);
    let side = u(HOUSING_SIDE);
    let top_w = u(HOUSING_TOP);
    let top = casing.top() + inset + top_w * 0.5;
    let clearance = port.top() - (top + top_w * 0.5);
    let housing = Rect::from_min_max(
        Pos2::new(casing.left() + inset, top),
        Pos2::new(
            casing.right() - inset,
            port.bottom() + clearance + side * 0.5,
        ),
    );
    list.rect_stroke(housing, 0.0, Stroke::new(side, COL_BTN_HOT));
    list.line_segment(
        [housing.left_top(), housing.right_top()],
        Stroke::new(top_w, COL_BTN_HOT),
    );
}

/// The USB-A receptacle `port` with its double border, and the tongue inside
/// it.
pub(in crate::app) fn collect_usb_a(list: &mut ShapeList, port: Rect, u: &impl Fn(f32) -> f32) {
    collect_bordered_rect_section(
        list,
        port,
        Some(u(PORT_ROUNDING)),
        Some(COL_DARK),
        DoubleBorderSpec::from_strokes_with_gap(
            StrokeSpec {
                width: u(PORT_INNER),
                color: COL_SILVER,
            },
            StrokeSpec {
                width: u(PORT_OUTER),
                color: COL_BTN_TEXT,
            },
            u(PORT_GAP),
        ),
    );
    let cavity = port.shrink(u(PORT_INNER) * 0.5 + u(CAVITY_INSET));
    let tongue_top = cavity.top() + u(TONGUE_TOP_PAD);
    let tongue_h = u(TONGUE_H)
        .min(cavity.height() * TONGUE_MAX_H_FRAC)
        .min((cavity.bottom() - tongue_top).max(1.0));
    let tongue_w = cavity.width() * TONGUE_W_FRAC;
    let tongue = Rect::from_min_size(
        Pos2::new(cavity.center().x - tongue_w * 0.5, tongue_top),
        Vec2::new(tongue_w, tongue_h),
    );
    let rounding = u(TONGUE_ROUNDING);
    list.rect_filled(tongue, rounding, COL_SILVER);
    list.rect_stroke(
        tongue,
        rounding,
        Stroke::new(
            u(TONGUE_OUTLINE),
            COL_DARK.gamma_multiply(TONGUE_OUTLINE_SHADE),
        ),
    );
}
