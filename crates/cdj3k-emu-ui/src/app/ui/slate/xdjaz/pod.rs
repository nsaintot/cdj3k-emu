//! The XDJ-AZ's browse pod: the CDJ-3000X's pod (see [`nav_pod`]), scaled to
//! end inside the outline printed round it, and that outline.

use cdj3k_emu_panel::Lamp;
use egui::{Pos2, Shape};

use super::lamp_tint;
use super::layout;
use super::paint::{self, legend_family, len, pt, stroke, LINE, RULE};
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::nav_pod::{self, NavPod};
use crate::app::ui::{paint_ring_glow, UiScale, COL_BTN_WHITE, RING_GLOW_SPREAD_REF};
use crate::app::CdjApp;

/// The pod's outline runs this far outside its keys, in drawing units.
const POD_INSET: f32 = 5.0;
/// The outer radius of the bezel round the browse knob, in drawing units.
pub(super) const POD_RING_R: f32 =
    nav_pod::BEZEL_OUTER_R * (layout::POD_KEY_OUTER_R - POD_INSET) / nav_pod::KEY_OUTER;
/// The straight segments in each of the outline's two arcs.
const OUTLINE_ARC_STEPS: usize = 16;

/// The browse pod, scaled so that its keys end [`POD_INSET`] inside the pod's
/// outline. The rotary lamp lights the gap between the knob and the bezel.
pub(super) fn draw_pod(app: &mut CdjApp, ui: &mut egui::Ui, p: &egui::Painter, layout: &UiScale) {
    let s = len(layout, layout::POD_KEY_OUTER_R - POD_INSET) / layout.sc(nav_pod::KEY_OUTER);
    let knob = layout::BROWSE_KNOB;
    let pod = NavPod::new(layout, pt(layout, knob.x, knob.y), s);
    let pressed = pod.interact(app, ui);
    pod.draw_keys(app, ui, legend_family);
    pod.paint_bezel(p);
    if let Some(c) = lamp_tint(app.mosi().lamp(Lamp::Rotary), COL_BTN_WHITE) {
        paint_ring_glow(
            p,
            pod.centre,
            (pod.r_outer + pod.bezel_inner) * 0.5,
            pod.bezel_inner - pod.r_outer,
            pod.u(RING_GLOW_SPREAD_REF),
            c,
        );
    }
    pod.paint_knob(p, app.nav_angle, pressed);
}

/// The pod's outline: arcs round the knob above and below, joined by
/// straight sides.
pub(super) fn collect_pod_outline(list: &mut ShapeList, layout: &UiScale) {
    let knob = layout::BROWSE_KNOB;
    let r = layout::POD_KEY_OUTER_R;
    let half_w = layout::POD.w * 0.5;
    let half_angle = (half_w / r).asin();
    let arc = |from: f32, to: f32| {
        (0..=OUTLINE_ARC_STEPS).map(move |i| {
            let a = from + (to - from) * i as f32 / OUTLINE_ARC_STEPS as f32;
            pt(layout, knob.x + r * a.sin(), knob.y - r * a.cos())
        })
    };
    let mut outline: Vec<Pos2> = arc(-half_angle, half_angle).collect();
    outline.extend(arc(
        std::f32::consts::PI - half_angle,
        std::f32::consts::PI + half_angle,
    ));
    list.add(Shape::convex_polygon(
        outline,
        paint::BACKGROUND,
        stroke(layout, RULE, LINE),
    ));
}
