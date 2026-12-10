//! The keys and pads of an XDJ-AZ deck: where each sits, its style, its
//! lamp and its button, and the dimensions of the keys the XDJ-AZ draws on
//! its own.

use cdj3k_emu_panel::mosi_frame::LedPart;
use cdj3k_emu_panel::{Btn, Lamp};
use egui::Color32;

use super::keys::{
    RectKey, RoundKey, BEAT_LOOP_KEY, CALL_KEY, DELETE_KEY, JUMP_KEY, LAMP_DOT, LAMP_KEY, LOOP_KEY,
    MEMORY_KEY, RELOOP_KEY, SEARCH_KEY, SYNC_KEY, TEMPO_RANGE_KEY, TEMPO_RESET_KEY, TRANSPORT_KEY,
};
use super::layout::{self, Spot};
use crate::app::ui::key_dims as dims;
use crate::app::ui::{
    COL_AMBER, COL_BLACK, COL_BLUE, COL_BTN_CUE, COL_BTN_OUTLINED_YELLOW, COL_BTN_PLAY,
    COL_BTN_WHITE, COL_RED,
};

/// How a key's lamp shows: on the stroke round its face, or on its legend.
#[derive(Clone, Copy)]
pub(super) enum Lit {
    Ring(Lamp, Color32),
    Legend(Lamp, Color32),
}

/// A round key of the deck: where it sits, its style, its fill (`None` for
/// the toolkit's silver face), its legend, its lamp, the legend's colour while
/// pressed, its widget id and its button.
pub(super) struct Round {
    pub(super) spot: Spot,
    pub(super) style: RoundKey,
    pub(super) fill: Option<Color32>,
    pub(super) legend: &'static str,
    pub(super) lit: Option<Lit>,
    pub(super) pressed_legend: Option<Color32>,
    pub(super) id: &'static str,
    pub(super) btn: Btn,
}

const fn round(
    spot: Spot,
    style: RoundKey,
    legend: &'static str,
    lit: Option<Lit>,
    id: &'static str,
    btn: Btn,
) -> Round {
    Round {
        spot,
        style,
        fill: Some(COL_BLACK),
        legend,
        lit,
        pressed_legend: None,
        id,
        btn,
    }
}

/// PLAY/PAUSE's legend is a little smaller than CUE's.
const PLAY_KEY: RoundKey = RoundKey {
    font: dims::PLAY_FONT,
    ..TRANSPORT_KEY
};

pub(super) const ROUND_KEYS: [Round; 20] = [
    round(
        layout::LOOP_IN,
        LOOP_KEY,
        "",
        Some(Lit::Ring(Lamp::LoopIn, COL_AMBER)),
        "loop_in",
        Btn::LoopIn,
    ),
    round(
        layout::LOOP_OUT,
        LOOP_KEY,
        "",
        Some(Lit::Ring(Lamp::LoopOut, COL_AMBER)),
        "loop_out",
        Btn::LoopOut,
    ),
    round(
        layout::RELOOP,
        RELOOP_KEY,
        LAMP_DOT,
        Some(Lit::Legend(Lamp::Reloop, COL_AMBER)),
        "reloop",
        Btn::Reloop,
    ),
    Round {
        pressed_legend: Some(COL_BTN_OUTLINED_YELLOW),
        ..round(
            layout::LOOP_4,
            BEAT_LOOP_KEY,
            "4",
            None,
            "loop_4",
            Btn::BeatloopHalf,
        )
    },
    Round {
        pressed_legend: Some(COL_BTN_OUTLINED_YELLOW),
        ..round(
            layout::LOOP_8,
            BEAT_LOOP_KEY,
            "8",
            None,
            "loop_8",
            Btn::Beatloop2x,
        )
    },
    round(
        layout::CALL_PREV,
        CALL_KEY,
        "◀",
        None,
        "call_prev",
        Btn::CallPrev,
    ),
    round(
        layout::CALL_NEXT,
        CALL_KEY,
        "▶",
        None,
        "call_next",
        Btn::CallNext,
    ),
    round(layout::DELETE, DELETE_KEY, "", None, "delete", Btn::Delete),
    round(layout::MEMORY, MEMORY_KEY, "", None, "memory", Btn::Memory),
    round(
        layout::VINYL_SPEED_ADJUST,
        LAMP_KEY,
        LAMP_DOT,
        Some(Lit::Legend(Lamp::VinylSpeedAdjust, COL_RED)),
        "vinyl_speed_adjust",
        Btn::VinylSpeedAdjust,
    ),
    round(
        layout::SLIP,
        LAMP_KEY,
        LAMP_DOT,
        Some(Lit::Legend(Lamp::Slip, COL_RED)),
        "slip",
        Btn::Slip,
    ),
    Round {
        fill: None,
        ..round(
            layout::TRACK_PREV,
            SEARCH_KEY,
            "ǀ◀◀",
            None,
            "track_prev",
            Btn::TrackPrev,
        )
    },
    Round {
        fill: None,
        ..round(
            layout::TRACK_NEXT,
            SEARCH_KEY,
            "▶▶ǀ",
            None,
            "track_next",
            Btn::TrackNext,
        )
    },
    Round {
        fill: None,
        ..round(
            layout::SEARCH_PREV,
            SEARCH_KEY,
            "◀◀",
            None,
            "search_prev",
            Btn::SearchPrev,
        )
    },
    Round {
        fill: None,
        ..round(
            layout::SEARCH_NEXT,
            SEARCH_KEY,
            "▶▶",
            None,
            "search_next",
            Btn::SearchNext,
        )
    },
    Round {
        pressed_legend: Some(COL_RED),
        ..round(
            layout::TEMPO_RANGE,
            TEMPO_RANGE_KEY,
            "",
            None,
            "tempo_range",
            Btn::TempoRange,
        )
    },
    round(
        layout::MASTER_TEMPO,
        LAMP_KEY,
        LAMP_DOT,
        Some(Lit::Legend(Lamp::MasterTempo, COL_RED)),
        "master_tempo",
        Btn::MasterTempo,
    ),
    round(
        layout::TEMPO_RESET,
        TEMPO_RESET_KEY,
        "",
        None,
        "tempo_reset",
        Btn::TempoReset,
    ),
    Round {
        fill: None,
        ..round(
            layout::CUE,
            TRANSPORT_KEY,
            "CUE",
            Some(Lit::Ring(Lamp::Cue, COL_BTN_CUE)),
            "cue",
            Btn::Cue,
        )
    },
    Round {
        fill: None,
        ..round(
            layout::PLAY,
            PLAY_KEY,
            "▶ / ⏸",
            Some(Lit::Ring(Lamp::Play, COL_BTN_PLAY)),
            "play",
            Btn::Play,
        )
    },
];

/// A rectangular key of the deck: where it sits, its style, its legend, its
/// lamp and the colour its legend takes while lit, whether the legend is
/// condensed, its legend's nudge in CDJ-3000X reference units, its widget id
/// and its button.
pub(super) struct Square {
    pub(super) spot: Spot,
    pub(super) style: RectKey,
    pub(super) legend: &'static str,
    pub(super) lit: Option<(Lamp, Color32)>,
    pub(super) condensed: bool,
    pub(super) nudge: f32,
    pub(super) id: &'static str,
    pub(super) btn: Btn,
}

const fn square(
    spot: Spot,
    style: RectKey,
    legend: &'static str,
    lit: Option<(Lamp, Color32)>,
    id: &'static str,
    btn: Btn,
) -> Square {
    Square {
        spot,
        style,
        legend,
        lit,
        condensed: false,
        nudge: 0.0,
        id,
        btn,
    }
}

/// MASTER's legend is condensed and larger than BEAT SYNC's.
const MASTER_KEY: RectKey = RectKey {
    font: dims::SYNC_MASTER_FONT,
    ..SYNC_KEY
};

pub(super) const RECT_KEYS: [Square; 5] = [
    square(
        layout::JUMP_PREV,
        JUMP_KEY,
        "◀",
        None,
        "jump_prev",
        Btn::BeatjumpPrev,
    ),
    square(
        layout::JUMP_NEXT,
        JUMP_KEY,
        "▶",
        None,
        "jump_next",
        Btn::BeatjumpNext,
    ),
    square(
        layout::BEAT_SYNC,
        SYNC_KEY,
        "BEAT\nSYNC",
        Some((Lamp::BeatSync, COL_BTN_WHITE)),
        "beat_sync",
        Btn::BeatSync,
    ),
    Square {
        condensed: true,
        nudge: dims::SYNC_MASTER_NUDGE,
        ..square(
            layout::MASTER,
            MASTER_KEY,
            "MASTER",
            Some((Lamp::Master, COL_BTN_OUTLINED_YELLOW)),
            "master",
            Btn::Master,
        )
    },
    square(
        layout::KEY_SYNC,
        SYNC_KEY,
        "KEY SYNC",
        Some((Lamp::KeySync, COL_BLUE)),
        "key_sync",
        Btn::KeySync,
    ),
];

/// A key that sits in a housing: SLIP REV, SHIFT and JOG MODE. Its spot is
/// the housing's outer outline. `lit` is its lamp and the colour its legend
/// takes while lit. SHIFT's face is the key's colour and its legend is framed;
/// the others have a black face. SLIP REV's legend is condensed.
pub(super) struct Housed {
    pub(super) spot: Spot,
    pub(super) legend: &'static str,
    pub(super) lit: Option<(Lamp, Color32)>,
    pub(super) framed: bool,
    pub(super) condensed: bool,
    pub(super) id: &'static str,
    pub(super) btn: Btn,
}

pub(super) const HOUSED_KEYS: [Housed; 3] = [
    Housed {
        spot: layout::SLIP_REVERSE,
        legend: "SLIP REV",
        lit: None,
        framed: false,
        condensed: true,
        id: "slip_reverse",
        btn: Btn::SlipReverse,
    },
    Housed {
        spot: layout::SHIFT,
        legend: "SHIFT",
        lit: None,
        framed: true,
        condensed: false,
        id: "shift",
        btn: Btn::Shift,
    },
    Housed {
        spot: layout::JOG_MODE,
        legend: "VINYL",
        lit: Some((Lamp::JogModeVinyl, COL_BLUE)),
        framed: false,
        condensed: false,
        id: "jog_mode",
        btn: Btn::JogMode,
    },
];

/// A rounded rectangle inside an outline, in drawing units: how far inside
/// the outline it runs, and its rounding.
#[derive(Clone, Copy)]
pub(super) struct Inset {
    pub(super) inset: f32,
    pub(super) rounding: f32,
}

const fn inset(inset: f32, rounding: f32) -> Inset {
    Inset { inset, rounding }
}

/// A housing's two nested outlines, inside its outer outline.
pub(super) const HOUSING_LINES: [Inset; 2] = [inset(0.0, 11.2), inset(3.35, 9.1)];

/// The key in a housing and its face, inside the housing's outer outline.
pub(super) const HOUSED_KEY: Inset = inset(16.2, 5.6);
pub(super) const HOUSED_FACE: Inset = inset(21.8, 1.9);

/// The ink height of a housed key's legend, and of SHIFT's, in drawing units.
pub(super) const HOUSED_LEGEND: f32 = 9.0;
pub(super) const SHIFT_LEGEND: f32 = 11.7;

/// SHIFT is a raised grey key: its colour up and pressed, and the colour of
/// its lit top edge.
pub(super) struct ShiftColours {
    pub(super) up: Color32,
    pub(super) down: Color32,
    pub(super) edge: Color32,
}

pub(super) const SHIFT_KEY: ShiftColours = ShiftColours {
    up: Color32::from_rgb(74, 74, 82),
    down: Color32::from_rgb(54, 54, 62),
    edge: Color32::from_rgb(112, 112, 122),
};

/// The height of SHIFT's lit top edge, in drawing units.
pub(super) const SHIFT_KEY_LIP: f32 = 1.5;

/// The frame round SHIFT's legend, in drawing units: its outer width and
/// height, its line width, and its rounding.
pub(super) struct LegendFrame {
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) line: f32,
    pub(super) rounding: f32,
}

pub(super) const SHIFT_FRAME: LegendFrame = LegendFrame {
    w: 55.2,
    h: 18.1,
    line: 1.2,
    rounding: 4.0,
};

/// A DECK SELECT key: its deck number, button, lamp and lamp colour.
#[derive(Clone, Copy)]
pub(super) struct DeckKey {
    pub(super) legend: &'static str,
    pub(super) btn: Btn,
    pub(super) lamp: Lamp,
    pub(super) colour: Color32,
}

const fn deck_key(legend: &'static str, btn: Btn, lamp: Lamp, colour: Color32) -> DeckKey {
    DeckKey {
        legend,
        btn,
        lamp,
        colour,
    }
}

/// The DECK SELECT keys of each deck, left key first. Decks 1 and 2 light
/// blue, decks 3 and 4 white.
pub(super) const DECK_SELECT: [[DeckKey; 2]; 2] = [
    [
        deck_key(
            "3",
            Btn::DeckSelectLeft,
            Lamp::DeckSelectLeft,
            COL_BTN_WHITE,
        ),
        deck_key("1", Btn::DeckSelectRight, Lamp::DeckSelectRight, COL_BLUE),
    ],
    [
        deck_key("2", Btn::DeckSelectLeft, Lamp::DeckSelectLeft, COL_BLUE),
        deck_key(
            "4",
            Btn::DeckSelectRight,
            Lamp::DeckSelectRight,
            COL_BTN_WHITE,
        ),
    ],
];

/// DECK SELECT, in drawing units: the rounding of each half's outer corners
/// at its outline and at the line inside it, how far inside the outline that
/// line runs, the key's rounding, the face inside the key with its inset
/// and rounding, and the ink height of the deck numbers.
pub(super) const DECK_SELECT_HALF_ROUNDING: [f32; 2] = [6.3, 2.3];
pub(super) const DECK_SELECT_HALF_INSET: f32 = 3.95;
pub(super) const DECK_SELECT_KEY_ROUNDING: f32 = 5.6;
pub(super) const DECK_SELECT_FACE: Inset = inset(5.6, 1.9);
pub(super) const DECK_SELECT_NUMERAL: f32 = 22.8;

/// A pad mode key: its legend, lamp and button.
#[derive(Clone, Copy)]
pub(super) struct PadMode {
    pub(super) legend: &'static str,
    pub(super) lamp: Lamp,
    pub(super) btn: Btn,
}

const fn pad_mode(legend: &'static str, lamp: Lamp, btn: Btn) -> PadMode {
    PadMode { legend, lamp, btn }
}

pub(super) const PAD_MODES: [PadMode; 4] = [
    pad_mode("HOT CUE", Lamp::PadHotCue, Btn::PadHotCue),
    pad_mode("BEAT LOOP", Lamp::PadBeatLoop, Btn::PadBeatLoop),
    pad_mode("SLIP LOOP", Lamp::PadSlipLoop, Btn::PadSlipLoop),
    pad_mode("BEAT JUMP", Lamp::PadBeatJump, Btn::PadBeatJump),
];

/// The LED part whose profile the pad mode buttons share. The XDJ-AZ gives
/// every part except the pads the same profile.
pub(super) const PAD_MODE_LED: LedPart = LedPart::Ring;

pub(super) const PADS: [Btn; 8] = [
    Btn::HotA,
    Btn::HotB,
    Btn::HotC,
    Btn::HotD,
    Btn::HotE,
    Btn::HotF,
    Btn::HotG,
    Btn::HotH,
];

/// A pad, in drawing units: its rounding, the line inside its rim with that
/// line's inset and rounding, and the square black face inside the rim.
pub(super) const PAD_ROUNDING: f32 = 8.0;
pub(super) const PAD_RIM_LINE: Inset = inset(3.5, 4.7);
pub(super) const PAD_FACE: f32 = 110.0;

/// A pad mode key, in drawing units: its rounding and the width of the
/// outline that is its lamp.
pub(super) const PAD_MODE_ROUNDING: f32 = 5.6;
pub(super) const PAD_MODE_RIM: f32 = 2.8;

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Rect;

    /// Every key and pad of a deck is its own button.
    #[test]
    fn each_deck_control_is_its_own_button() {
        let mut btns: Vec<Btn> = ROUND_KEYS.iter().map(|k| k.btn).collect();
        btns.extend(RECT_KEYS.iter().map(|k| k.btn));
        btns.extend(HOUSED_KEYS.iter().map(|k| k.btn));
        btns.extend(PAD_MODES.map(|m| m.btn));
        btns.extend(PADS);
        for (i, a) in btns.iter().enumerate() {
            assert!(!btns[i + 1..].contains(a), "{a:?} is drawn twice");
        }
    }

    /// No two keys of a deck overlap, so a click presses one key.
    #[test]
    fn keys_do_not_overlap() {
        let rects: Vec<Rect> = ROUND_KEYS
            .iter()
            .map(|k| k.spot.rect())
            .chain(RECT_KEYS.iter().map(|k| k.spot.rect()))
            .chain(HOUSED_KEYS.iter().map(|k| k.spot.rect()))
            .chain(layout::PAD_MODES.map(Spot::rect))
            .collect();
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                assert!(!a.intersects(*b), "{a:?} overlaps {b:?}");
            }
        }
    }
}
