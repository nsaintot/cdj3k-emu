//! Builds MISO frames and injects them for each control.
//!
//! Every path on `CdjApp` that changes state calls [`CdjApp::inject`] with a
//! new frame from [`CdjApp::build_current_frame`], so every frame carries the
//! held buttons. The frame is the player's own encoding of
//! [`CdjApp::panel_state`].

use cdj3k_emu_panel::miso_frame::{JogState, PanelState};
use cdj3k_emu_panel::mosi_frame::{LampState, MosiFrame};
use cdj3k_emu_panel::Lamp;

use super::{CdjApp, DeckInputs};

impl CdjApp {
    pub(super) fn inject(&mut self, frame_bytes: Vec<u8>) {
        puffin::profile_function!();
        self.ctrl_stream.inject(&frame_bytes);
        self.last_miso = frame_bytes;
    }

    /// The full current control state. The button bits are already in the
    /// player's frame; the player's encoder places the analog fields.
    pub(super) fn panel_state(&self) -> PanelState {
        let (first, second) = if self.deck == 0 {
            (&self.inputs, &self.other_deck)
        } else {
            (&self.other_deck, &self.inputs)
        };
        PanelState {
            pressed: self
                .held_btn
                .iter()
                .chain(&self.latched_btns)
                .chain(&self.api.btns)
                .copied()
                .collect(),
            cleared: self.cleared_bits.clone(),
            tempo: first.tempo,
            jog: first.jog_state(),
            tempo2: second.tempo,
            jog2: second.jog_state(),
            rotary: self.rotary,
            beat_loop: self.beat_loop,
            direction: self.direction,
            vinyl: self.vinyl_speed,
            touch: self.lcd_touch,
            power: true,
        }
    }

    /// The MISO frame for the full current control state. Every inject path
    /// builds its frame here.
    pub(super) fn build_current_frame(&self) -> Vec<u8> {
        self.model.encode(&self.panel_state())
    }

    /// The current control state with the power flag cleared, which the guest
    /// reads as power off.
    pub(super) fn power_off_frame(&self) -> Vec<u8> {
        let state = PanelState {
            power: false,
            ..self.panel_state()
        };
        self.model.encode(&state)
    }

    pub(super) fn inject_jog(&mut self) {
        self.inject(self.build_current_frame());
    }

    pub(super) fn inject_rotary(&mut self) {
        self.inject(self.build_current_frame());
    }

    pub(super) fn inject_tempo(&mut self) {
        self.inject(self.build_current_frame());
    }

    /// The latest LED frame, read through the map of the player on screen.
    /// While the second deck is active (see [`Self::with_deck`]),
    /// [`MosiFrame::lamp`] and the other reads without a deck argument report
    /// on that deck, so the shared jog drawing shows that deck's lamps.
    pub(crate) fn mosi(&self) -> MosiFrame<'_> {
        self.model.mosi_view(&self.led_state.frame, self.deck)
    }

    /// What the latest LED frame says about `lamp` of the active deck (see
    /// [`Self::with_deck`]), or `None` on a player without it.
    pub(super) fn deck_lamp(&self, lamp: Lamp) -> Option<LampState> {
        self.mosi().lamp(lamp)
    }

    /// Whether the player on screen has a second deck, as the XDJ-AZ does.
    pub(super) fn has_second_deck(&self) -> bool {
        self.model.decks() > 1
    }

    /// Looks up a button by its written name (see
    /// [`Model::button_by_name`](cdj3k_emu_panel::Model::button_by_name)).
    pub(super) fn btn_by_name(&self, name: &str) -> Option<(usize, u8)> {
        self.model.button_by_name(name)
    }

    pub(super) fn inject_touch(&mut self, _x: u16, _y: u16) {
        // self.lcd_touch is already updated by the caller.
        self.inject(self.build_current_frame());
    }

    pub(super) fn inject_vinyl(&mut self) {
        self.inject(self.build_current_frame());
    }
}

impl DeckInputs {
    /// This deck's jog wheel in the panel state's units.
    fn jog_state(&self) -> JogState {
        JogState {
            pos: self.jog_pos,
            vel: self.jog_vel,
            touch: self.jog_touch,
            revs: self.jog_revs,
            rps: self.jog_rps,
            // The CDJ-3000's touch byte carries the hand in bit 0, the release
            // pulse included.
            touched: self.jog_touch & 0x01 != 0,
        }
    }
}
