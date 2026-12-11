//! The XDJ-AZ's cabinet: its outline, the housing that stands above it round
//! the screen, the panels set into it, and the rules printed between controls.

use egui::epaint::CornerRadiusF32;
use egui::{Shape, StrokeKind};

use super::layout::{self, Spot};
use super::paint::{
    self, hline, len, pt, rect, stroke, vline, HEAVY_RULE, LINE, OUTLINE, PRINT, RULE,
};
use super::BODY;
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::{compass_unit, UiScale};

/// Collects the chassis into `out` for caching.
pub(super) fn collect_chassis(out: &mut ShapeList, layout: &UiScale) {
    collect_cabinet(out, layout);
    let rounding = len(layout, layout::PANEL_ROUNDING);
    for panel in [
        layout::DECK_PANELS[0],
        layout::DECK_PANELS[1],
        layout::MIXER_PANEL,
    ] {
        out.rect_stroke(
            rect(layout, panel, 0.0),
            rounding,
            stroke(layout, RULE, LINE),
        );
    }
    let [lip_left, lip_right] = layout::HOUSING_LIP;
    for span in [[0.0, lip_left], [lip_right, layout::DRAWING_W]] {
        hline(out, layout, layout::TOP_PANEL_LINE, span, RULE);
    }
    collect_housing(out, layout);
    collect_rules(out, layout);
    collect_power(out, layout);
}

/// The cabinet below the housing, and the edge of its front face.
fn collect_cabinet(out: &mut ShapeList, layout: &UiScale) {
    let rounding = len(layout, layout::CABINET_ROUNDING);
    let body = rect(layout, BODY, 0.0);
    out.rect_filled(body, rounding, paint::BACKGROUND);
    out.rect_stroke(body, rounding, stroke(layout, OUTLINE, LINE));
    let across = [
        layout::CABINET_ROUNDING,
        layout::DRAWING_W - layout::CABINET_ROUNDING,
    ];
    hline(out, layout, layout::FRONT[1], across, RULE);
}

/// The housing round the screen: its outline, the line round its foot, the
/// line across its face, and the screen's frame. The housing covers the
/// cabinet's top edge behind it.
fn collect_housing(out: &mut ShapeList, layout: &UiScale) {
    let housing = rect(
        layout,
        Spot::edges(
            layout::HOUSING_LEFT,
            0.0,
            layout::HOUSING_RIGHT,
            layout::HOUSING_FOOT[0],
        ),
        0.0,
    );
    let r = len(layout, layout::HOUSING_ROUNDING);
    let corners = CornerRadiusF32 {
        nw: r,
        ne: r,
        sw: 0.0,
        se: 0.0,
    };
    out.add(Shape::rect_filled(housing, corners, paint::BACKGROUND));
    out.add(Shape::rect_stroke(
        housing,
        corners,
        stroke(layout, OUTLINE, LINE),
        StrokeKind::Middle,
    ));
    let [left, right] = layout::HOUSING_LIP;
    let foot = layout::HOUSING_FOOT[1];
    out.add(Shape::line(
        vec![
            pt(layout, left, layout::SIDE_TOP),
            pt(layout, left, foot),
            pt(layout, right, foot),
            pt(layout, right, layout::SIDE_TOP),
        ],
        stroke(layout, RULE, LINE),
    ));
    let across = [
        layout::HOUSING_LEFT + HOUSING_FACE_INSET,
        layout::HOUSING_RIGHT - HOUSING_FACE_INSET,
    ];
    hline(out, layout, layout::HOUSING_FACE, across, RULE);

    let frame = rect(layout, layout::SCREEN_FRAME, 0.0);
    let rounding = len(layout, layout::SCREEN_FRAME_ROUNDING);
    out.rect_stroke(frame, rounding, stroke(layout, RULE, LINE));
}

/// The rules printed between controls: the MIC and MASTER headings, the
/// lines that set off QUANTIZE and the USB slots, the microphones' leads, and
/// the mixer's columns and rows.
fn collect_rules(out: &mut ShapeList, layout: &UiScale) {
    for half in layout::MIC_RULE.into_iter().chain(layout::MASTER_RULE) {
        hline(out, layout, layout::HEADING_Y, half, HEAVY_RULE);
    }
    for x in layout::DIVIDERS {
        vline(out, layout, x, layout::DIVIDER_Y, RULE);
    }
    for mic in layout::MIC_ON {
        for lead in layout::MIC_LEADS.into_iter().chain(layout::MIC_LINKS) {
            hline(out, layout, mic.y, lead, RULE);
        }
    }
    for span in layout::TALK_LINKS {
        vline(out, layout, layout::MIC_ON[0].x, span, RULE);
    }

    let [left, right] = layout::MIXER_COLUMNS;
    let edge = layout::MIXER_PANEL.x - layout::MIXER_PANEL.w * 0.5 + MIXER_RULE_INSET;
    let rows = [layout::MIXER_LINES_TOP, layout::MIXER_LINES_BOTTOM];
    vline(out, layout, left, rows, HEAVY_RULE);
    vline(out, layout, right, rows, HEAVY_RULE);
    for x in layout::CHANNEL_DIVIDERS {
        for span in CHANNEL_DIVIDER_SPANS {
            vline(out, layout, x, span, RULE);
        }
    }
    hline(out, layout, layout::SOUND_COLOR_TOP, [edge, left], RULE);
    hline(out, layout, layout::EQ_BOTTOM, [left, right], RULE);
    hline(out, layout, layout::CUE_ROW_TOP, [edge, right], RULE);

    let fx = rect(layout, layout::BEAT_FX_BOX, 0.0);
    let rounding = len(layout, FX_BOX_ROUNDING);
    out.rect_stroke(fx, rounding, stroke(layout, RULE, LINE));
    let lower = rect(
        layout,
        Spot::edges(
            layout::BEAT_FX_BOX.x - layout::BEAT_FX_BOX.w * 0.5,
            layout::FX_BOX_TOP,
            layout::BEAT_FX_BOX.x + layout::BEAT_FX_BOX.w * 0.5,
            layout::FRONT[0] - FX_BOX_BOTTOM_GAP,
        ),
        0.0,
    );
    out.rect_stroke(lower, rounding, stroke(layout, RULE, LINE));
}

/// The spans of the lines between channel strips: the EQ section, the COLOR
/// row, the CUE row, and the short line under the fader scale.
const CHANNEL_DIVIDER_SPANS: [[f32; 2]; 4] = [
    [927.9, 1482.9],
    [1502.1, 1658.1],
    [1674.9, 1818.9],
    [2069.1, 2120.7],
];

/// The line across the housing's face stops this far inside its sides, and
/// the mixer's rules start this far inside its left edge, in drawing units.
const HOUSING_FACE_INSET: f32 = 4.0;
const MIXER_RULE_INSET: f32 = 6.0;
/// The BEAT FX boxes' rounding, and the lower box's gap to the front edge,
/// in drawing units.
const FX_BOX_ROUNDING: f32 = 6.0;
const FX_BOX_BOTTOM_GAP: f32 = 4.0;
/// The power switch's tab rounding, in drawing units.
const POWER_TAB_ROUNDING: f32 = 3.0;
/// The power symbol's arc: its centre's drop below the symbol's centre and
/// its radius, as shares of the symbol's height and width; where it starts
/// and how far it sweeps, in degrees clockwise from 12 o'clock; and its
/// segments. Its lines are [`POWER_LINE`] drawing units wide.
const POWER_ARC_DY: f32 = 0.08;
const POWER_ARC_R: f32 = 0.45;
const POWER_ARC_START: f32 = 35.0;
const POWER_ARC_SWEEP: f32 = 290.0;
const POWER_ARC_STEPS: usize = 24;
const POWER_LINE: f32 = 2.0;

/// The power switch's tab, the power lamp and the power symbol.
fn collect_power(out: &mut ShapeList, layout: &UiScale) {
    let tab = rect(layout, layout::POWER_TAB, 0.0);
    let rounding = len(layout, POWER_TAB_ROUNDING);
    out.rect_filled(tab, rounding, paint::BACKGROUND);
    out.rect_stroke(tab, rounding, stroke(layout, RULE, LINE));
    out.rect_filled(rect(layout, layout::POWER_LAMP, 0.0), 0.0, PRINT);
    let symbol = layout::POWER_SYMBOL;
    let centre = pt(layout, symbol.x, symbol.y + symbol.h * POWER_ARC_DY);
    let r = len(layout, symbol.w * POWER_ARC_R);
    let arc: Vec<_> = (0..=POWER_ARC_STEPS)
        .map(|i| {
            let deg = POWER_ARC_START + POWER_ARC_SWEEP * i as f32 / POWER_ARC_STEPS as f32;
            centre + compass_unit(deg) * r
        })
        .collect();
    let line = stroke(layout, POWER_LINE, PRINT);
    out.add(Shape::line(arc, line));
    out.line_segment(
        [
            pt(layout, symbol.x, symbol.y - symbol.h * 0.5),
            pt(layout, symbol.x, symbol.y),
        ],
        line,
    );
}
