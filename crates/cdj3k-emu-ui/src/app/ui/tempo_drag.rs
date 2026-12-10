//! The tempo fader's drag, shared by every slate.

use egui::{Rect, Sense};

use crate::app::CdjApp;

/// A dragged value within this distance of 0.5 snaps to 0.5.
const TEMPO_CENTER_SNAP_ZONE: f32 = 0.02;

impl CdjApp {
    /// Moves the tempo while `hit` is dragged. The pointer sets tempo 0 at
    /// screen height `top` and 1 at `top + span`, and snaps to the centre
    /// detent near 0.5.
    pub(in crate::app) fn drag_tempo(&mut self, ui: &mut egui::Ui, hit: Rect, top: f32, span: f32) {
        let drag = ui.interact(hit, ui.id().with("tempo_slider"), Sense::drag());
        if !drag.dragged() {
            return;
        }
        let Some(ptr) = drag.interact_pointer_pos() else {
            return;
        };
        let t = ((ptr.y - top) / span).clamp(0.0, 1.0);
        let t = if (t - 0.5).abs() < TEMPO_CENTER_SNAP_ZONE {
            0.5
        } else {
            t
        };
        let prev = self.inputs.tempo;
        self.inputs.tempo = t;
        if (t - prev).abs() > 1e-4 {
            self.inject_tempo();
        }
    }
}
