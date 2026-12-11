//! Draws the NAV rotary: the shared browse pod (see
//! [`nav_pod`](crate::app::ui::nav_pod)) and the encoder's glow ring.

use cdj3k_emu_panel::{mosi_frame, Lamp};
use egui::{Color32, FontFamily, Pos2};

use crate::app::ui::nav_pod::NavPod;
use crate::app::ui::{paint_ring_glow, RING_GLOW_SPREAD_REF};
use crate::app::CdjApp;

use super::super::UiScale;
use super::*;

/// Vertical position of the nav rotary center within MODES_COL_REF, from 0 at
/// the top to 1 at the bottom.
pub(super) const NAV_CENTER_V: f32 = layout::NAV_POD_V;
/// Horizontal position of the nav rotary center within MODES_COL_REF.
pub(super) const NAV_CENTER_U: f32 = layout::NAV_POD_U;
/// The size multiplier for the pod's reference dimensions.
const NAV_SIZE_SCALE: f32 = 1.00;
/// Ring glow when the deck lights the encoder but sends no ring colour.
const NAV_ENCODER_GLOW_COL: Color32 = Color32::from_rgb(182, 220, 220);
/// Width of the lit ring, in reference units. Its light spreads
/// [`RING_GLOW_SPREAD_REF`] past each edge, clipped to the pod.
const NAV_ENCODER_MAIN_W_REF: f32 = 8.0;

pub(super) fn draw_nav_rotary(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    layout: &UiScale,
) {
    let center = layout.sp_in_rect(MODES_COL_REF, NAV_CENTER_U, NAV_CENTER_V);
    let pod = NavPod::new(layout, center, NAV_SIZE_SCALE);
    let pressed = pod.interact(app, ui);
    pod.draw_keys(app, ui, |_| FontFamily::Proportional);
    // The pod block is drawn over the extended screen, so its bloom is kept
    // there.
    app.bloom_keeps.push(crate::app::bloom::BloomKeep {
        centre: center,
        core_r: 0.0,
        outer_r: pod.keys_outer + pod.key_edge(),
        half_w: pod.half_width(),
        tan_a: 0.0,
    });
    let bezel_clip = pod.paint_bezel(p);
    paint_encoder_glow(app, &bezel_clip, layout, center, pod.bezel_inner);
    pod.paint_knob(p, app.nav_angle, pressed);
}

/// Paints the encoder's glow ring while the deck lights the ring or the
/// encoder LED.
fn paint_encoder_glow(
    app: &CdjApp,
    bezel_clip: &egui::Painter,
    layout: &UiScale,
    center: Pos2,
    bezel_inner_r: f32,
) {
    // The selector ring is an RGB lamp of its own; the encoder bit only
    // says the ring is on, and carries no colour.
    let mosi = app.mosi();
    let ring_col = mosi
        .rgb(Lamp::Rotary)
        .and_then(|(r, g, b)| app.mosi().led_color(mosi_frame::LedPart::Ring, r, g, b));
    let encoder_on = ring_col.is_some() || mosi.lit(Lamp::Encoder);
    if encoder_on {
        // The fallback colour applies when the encoder is lit without a ring
        // colour.
        let glow_col = ring_col.unwrap_or(NAV_ENCODER_GLOW_COL);
        let main_w = layout.sc(NAV_ENCODER_MAIN_W_REF);
        // The lamp follows the bezel ring, which the button block cuts flat
        // at its sides, so the light is cut there too.
        let spread = layout.sc(RING_GLOW_SPREAD_REF * NAV_SIZE_SCALE);
        paint_ring_glow(bezel_clip, center, bezel_inner_r, main_w, spread, glow_col);
    }
}
