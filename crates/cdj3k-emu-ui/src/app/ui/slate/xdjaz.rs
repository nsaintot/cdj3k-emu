//! XDJ-AZ slate: a landscape unit with a deck on each side of the mixer and the
//! screen in a housing above the mixer.
//!
//! The layout comes from the top-panel drawing in the owner's manual (see
//! [`layout`]). Each deck's section draws inside [`CdjApp::with_deck`], so its
//! jog wheel, tempo fader, keys and lamps are that deck's. The unit's own keys
//! (the browse keys, LOAD 1-4, MIXER SETTINGS, QUANTIZE and the USB STOP keys)
//! press the unit's buttons. The mixer's knobs and faders, the effect keys
//! and the MIC and MASTER controls are only drawn: the UI does not move them,
//! and the encoder holds the channel faders, crossfader, master LEVEL and TRIM
//! at the middle of their travel.

mod deck_keys;
mod draw_chassis;
mod draw_deck;
mod draw_mixer;
pub(in crate::app) mod jog_display;
mod keys;
mod layout;
mod legends;
mod mixer_parts;
mod paint;
mod pod;
mod usb;

use cdj3k_emu_panel::mosi_frame::{self, LampState, StepLed};
use egui::{Color32, Rect};

use super::card::{Card, CardGlyph, ConsoleGlyph};
use super::{fraction_of, Slate};
use crate::app::ui::{debug_align_squares, UiScale};
use crate::app::CdjApp;
use layout::Spot;

/// The reference canvas: the drawing's size in reference units. The window
/// keeps its aspect.
pub(in crate::app) const REF_W: f32 = layout::DRAWING_W * layout::K;
pub(in crate::app) const REF_H: f32 = layout::DRAWING_H * layout::K;

pub(in crate::app) const SLATE: Slate = Slate {
    ref_canvas: (REF_W, REF_H),
    accent: Color32::from_rgb(72, 200, 150),
    card: Card {
        subtitle: "10.1-inch touch display",
        era: "2024",
        glyph: CardGlyph::Console(&CARD_GLYPH),
    },
    draw_panel,
};

/// The picker card's miniature.
const CARD_GLYPH: ConsoleGlyph = ConsoleGlyph {
    canvas: (REF_W, REF_H),
    body: fraction_of(BODY.rect(), REF_W, REF_H),
    tower: fraction_of(HOUSING.rect(), REF_W, REF_H),
    screen: fraction_of(layout::LCD.rect(), REF_W, REF_H),
    jogs: [
        fraction_of(layout::JOG.rect(), REF_W, REF_H),
        fraction_of(layout::JOG.on_deck(1).rect(), REF_W, REF_H),
    ],
    pads: [
        fraction_of(pad_block(0), REF_W, REF_H),
        fraction_of(pad_block(1), REF_W, REF_H),
    ],
    faders: [
        fraction_of(channel_fader(0), REF_W, REF_H),
        fraction_of(channel_fader(1), REF_W, REF_H),
        fraction_of(channel_fader(2), REF_W, REF_H),
        fraction_of(channel_fader(3), REF_W, REF_H),
    ],
    jog_hub: JOG_HUB,
    tempos: [
        fraction_of(layout::TEMPO_FRAME.rect(), REF_W, REF_H),
        fraction_of(layout::TEMPO_FRAME.on_deck(1).rect(), REF_W, REF_H),
    ],
    keys: [
        fraction_of(layout::CUE.rect(), REF_W, REF_H),
        fraction_of(layout::PLAY.rect(), REF_W, REF_H),
        fraction_of(layout::CUE.on_deck(1).rect(), REF_W, REF_H),
        fraction_of(layout::PLAY.on_deck(1).rect(), REF_W, REF_H),
    ],
    pod: fraction_of(layout::POD.rect(), REF_W, REF_H),
    pod_ring_r: pod::POD_RING_R * layout::K,
};

/// The jog display's radius as a fraction of the jog's, as the slate draws
/// it.
const JOG_HUB: f32 = 0.38;

/// The cabinet below the housing, from the top of the side panels to the
/// front edge.
const BODY: Spot = Spot::edges(0.0, layout::SIDE_TOP, layout::DRAWING_W, layout::FRONT[2]);
/// The housing round the screen, from the cabinet's top to its foot.
const HOUSING: Spot = Spot::edges(
    layout::HOUSING_LEFT,
    0.0,
    layout::HOUSING_RIGHT,
    layout::HOUSING_FOOT[1],
);

/// Deck `deck`'s eight pads as one block, in reference units.
const fn pad_block(deck: usize) -> Rect {
    let half = layout::PAD_SIZE * 0.5;
    Spot::edges(
        layout::PAD_COLUMNS[0] - half,
        layout::PAD_ROWS[0] - half,
        layout::PAD_COLUMNS[3] + half,
        layout::PAD_ROWS[1] + half,
    )
    .on_deck(deck)
    .rect()
}

/// The slot of channel fader `strip`, counted from the left, in reference
/// units.
const fn channel_fader(strip: usize) -> Rect {
    let slot = layout::CHANNEL_FADER_SLOT;
    Spot::new(
        slot.x + strip as f32 * layout::CHANNEL_PITCH,
        slot.y,
        slot.w,
        slot.h,
    )
    .rect()
}

/// The drive of a dim hot cue pad. A dim lamp shows the level of a pad at
/// this drive.
const DIM_PAD_DRIVE: u8 = 0x0c;

/// What a lamp in `state` shows: `lit` at full, `lit` faded toward grey as
/// a dim pad is, and `None` while it is off or the player lacks it.
fn lamp_tint(state: Option<LampState>, lit: Color32) -> Option<Color32> {
    let step = match state? {
        LampState::Step(step) => step,
        other if other.drive() > 0 => StepLed::Full,
        _ => StepLed::Off,
    };
    match step {
        StepLed::Full => Some(lit),
        StepLed::Medium => {
            let level = mosi_frame::pad_level(DIM_PAD_DRIVE, 0, 0)?;
            let fade = |v: u8| {
                let grey = mosi_frame::PAD_DIM_GREY;
                (grey + (v as f32 - grey) * level).round() as u8
            };
            Some(Color32::from_rgb(
                fade(lit.r()),
                fade(lit.g()),
                fade(lit.b()),
            ))
        }
        StepLed::Off => None,
    }
}

fn draw_panel(app: &mut CdjApp, ui: &mut egui::Ui) {
    // Fit to `max_rect`: the clip rect still spans the window when a panel
    // sits above.
    let layout = UiScale::fit(ui.max_rect().shrink(2.0), REF_W, REF_H);
    let p = ui.painter().clone();
    let ppp = ui.ctx().pixels_per_point();

    p.rect_filled(ui.max_rect(), 0.0, paint::SURROUND);
    app.frame_shape_count += app
        .inputs
        .caches
        .chassis_bg
        .paint(&p, &layout, ppp, |list| {
            draw_chassis::collect_chassis(list, &layout);
        });
    {
        puffin::profile_scope!("draw_mixer");
        draw_mixer::draw_mixer(app, ui, &p, &layout);
    }
    for deck in 0..2 {
        puffin::profile_scope!("draw_deck");
        // Scope each deck's widget ids, so the two decks draw with the same
        // code and ids without clashing.
        ui.push_id(("deck", deck), |ui| {
            app.with_deck(deck, |app| draw_deck::draw_deck(app, ui, &p, &layout, deck));
        });
    }

    debug_align_squares(&p, &layout, REF_W, REF_H);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dim lamp keeps its hue and fades toward grey: dim yellow stays
    /// yellow, dim white is a light grey.
    #[test]
    fn a_dim_lamp_fades_toward_grey() {
        let dim = Some(LampState::Step(StepLed::Medium));
        let yellow = lamp_tint(dim, Color32::from_rgb(255, 200, 0)).unwrap();
        assert!(yellow.r() > yellow.g() && yellow.g() > yellow.b());
        assert!(yellow.r() > 150 && yellow.b() > 30, "{yellow:?}");
        let white = lamp_tint(dim, Color32::WHITE).unwrap();
        assert_eq!(white.r(), white.b());
        assert!((140..180).contains(&white.r()), "{white:?}");
    }

    /// The shared jog assembly fits the jog wheel.
    #[test]
    fn the_jog_assembly_fits_the_jog_wheel() {
        let jog = layout::JOG.rect();
        let assembly = 2.0 * crate::app::ui::draw_jog::JOG_OUTER_2_STROKE_RADIUS;
        assert!((jog.width() - assembly).abs() < 4.0, "{}", jog.width());
    }

    /// The screen keeps the 1280 x 800 panel's shape and fits its glass.
    #[test]
    fn the_screen_fits_the_glass() {
        let lcd = layout::LCD.rect();
        assert!((lcd.width() / lcd.height() - 1.6).abs() < 0.002);
        assert!(layout::GLASS.rect().expand(0.5).contains_rect(lcd));
    }

    /// The right deck's controls stay on the right deck's panel.
    #[test]
    fn the_right_deck_fits_its_panel() {
        let panel = layout::DECK_PANELS[1].rect();
        for spot in [
            layout::JOG,
            layout::TEMPO_FRAME,
            layout::MEMORY,
            layout::LOOP_IN,
            layout::PLAY,
        ] {
            let r = spot.on_deck(1).rect();
            assert!(panel.contains_rect(r), "{r:?}");
        }
    }

    /// Every control of the mixer lies on the mixer panel.
    #[test]
    fn the_mixer_controls_fit_the_mixer_panel() {
        let panel = layout::MIXER_PANEL.rect();
        let strip = |s: Spot| {
            [0.0, 3.0 * layout::CHANNEL_PITCH].map(|dx| Spot::new(s.x + dx, s.y, s.w, s.h))
        };
        let mut spots = vec![
            layout::CROSSFADER_SLOT,
            layout::FX_ON,
            layout::X_PAD,
            layout::HEADPHONES_LEVEL,
        ];
        spots.extend(layout::CHANNEL_KNOBS.into_iter().flat_map(strip));
        spots.extend(strip(layout::CHANNEL_FADER_CAP));
        for spot in spots {
            assert!(panel.contains_rect(spot.rect()), "{spot:?}");
        }
    }
}
