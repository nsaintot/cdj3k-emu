//! Where the XDJ-AZ's controls sit.
//!
//! Positions come from the top-panel line drawing in the owner's manual. The
//! unit is the drawing's own: a tenth of a point, measured right and down from
//! the cabinet's top-left corner. [`Spot`] turns a position into reference
//! units at [`K`] units per drawing unit. A control's size is its outline,
//! which for a key with a double border is the outer stroke.
//!
//! The right deck repeats the left deck [`DECK2_DX`] units to the right, with
//! its controls in the same left-to-right order.

use egui::{Pos2, Rect};

/// Reference units per drawing unit. At this scale the jog wheel, 1038.8 units
/// across, is as wide as the shared jog assembly.
pub(super) const K: f32 = 2.04;

/// The cabinet's size, with the feet under its front edge.
pub(super) const DRAWING_W: f32 = 4195.4;
pub(super) const DRAWING_H: f32 = 2362.5;

/// Evenly spaced marks along one axis: the first mark's position and the
/// pitch between marks, in drawing units.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pitch {
    pub first: f32,
    pub pitch: f32,
}

impl Pitch {
    pub(super) const fn new(first: f32, pitch: f32) -> Self {
        Self { first, pitch }
    }

    /// The position of mark `i`.
    pub(super) fn at(self, i: usize) -> f32 {
        self.first + self.pitch * i as f32
    }
}

/// A printed rule in two halves: its height and the left and right ends of
/// each half, in drawing units.
#[derive(Clone, Copy, Debug)]
pub(super) struct SplitRule {
    pub y: f32,
    pub halves: [[f32; 2]; 2],
}

/// How far right the right deck's controls are from the left deck's.
pub(super) const DECK2_DX: f32 = 2765.7;

/// A control's centre and outer size, in drawing units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Spot {
    pub(super) const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// A round control `d` units across.
    pub(super) const fn round(x: f32, y: f32, d: f32) -> Self {
        Self::new(x, y, d, d)
    }

    /// The spot whose edges are `left`, `top`, `right` and `bottom`.
    pub(super) const fn edges(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self::new(
            (left + right) * 0.5,
            (top + bottom) * 0.5,
            right - left,
            bottom - top,
        )
    }

    /// The same control on deck `deck`: 0 for the left deck, 1 for the right.
    pub(super) const fn on_deck(self, deck: usize) -> Self {
        Self {
            x: self.x + deck as f32 * DECK2_DX,
            ..self
        }
    }

    /// The outline, in reference units.
    pub(super) const fn rect(self) -> Rect {
        let (hw, hh) = (self.w * 0.5 * K, self.h * 0.5 * K);
        Rect::from_min_max(
            Pos2::new(self.x * K - hw, self.y * K - hh),
            Pos2::new(self.x * K + hw, self.y * K + hh),
        )
    }
}

// ── The cabinet ───────────────────────────────────────────────────────────────

/// The top of the side panels, and the housing that stands above them around
/// the screen. The housing's top is the cabinet's top, and only its top
/// corners are rounded.
pub(super) const SIDE_TOP: f32 = 281.1;
pub(super) const HOUSING_LEFT: f32 = 1415.5;
pub(super) const HOUSING_RIGHT: f32 = 2784.1;
pub(super) const HOUSING_ROUNDING: f32 = 9.0;
/// The line across the housing's face below its top edge.
pub(super) const HOUSING_FACE: f32 = 30.9;
/// The housing's foot, a double line just above the mixer panel. The second
/// line runs on up the housing's sides to the cabinet's top, at these
/// distances from the drawing's left edge.
pub(super) const HOUSING_FOOT: [f32; 2] = [893.1, 895.5];
pub(super) const HOUSING_LIP: [f32; 2] = [1413.1, 2786.8];
/// The cabinet's front edge: the panels end at the first line, and the front
/// face shows between the next two.
pub(super) const FRONT: [f32; 3] = [2325.9, 2332.5, 2357.7];
/// Corner radius of the cabinet's outline.
pub(super) const CABINET_ROUNDING: f32 = 24.0;

/// The line across the cabinet's top, above the MIC and MASTER controls. It
/// runs from the cabinet's sides to the housing.
pub(super) const TOP_PANEL_LINE: f32 = 306.9;
/// The panels set into the cabinet: the decks, and the mixer between them.
pub(super) const DECK_PANELS: [Spot; 2] = [
    Spot::edges(7.9, 627.3, 1404.7, 2325.9),
    Spot::edges(2794.9, 627.3, 4186.6, 2325.9),
];
pub(super) const MIXER_PANEL: Spot = Spot::edges(1416.7, 903.9, 2782.9, 2325.9);
pub(super) const PANEL_ROUNDING: f32 = 4.0;
/// The areas whose controls are drawn but do nothing: the mixer panel
/// without the MIXER SETTINGS block at its top left, and the MIC and MASTER
/// panels from their heading rule down to the deck panels' top edge.
pub(super) const DRAWN_ONLY: [Spot; 4] = [
    Spot::edges(MIXER_COLUMNS[0], 903.9, 2782.9, 2325.9),
    Spot::edges(1416.7, SOUND_COLOR_TOP, MIXER_COLUMNS[0], 2325.9),
    Spot::edges(
        MIC_RULE[0][0] - DRAWN_ONLY_MARGIN,
        HEADING_Y - DRAWN_ONLY_MARGIN,
        DIVIDERS[0],
        DRAWN_ONLY_BOTTOM,
    ),
    Spot::edges(
        MASTER_RULE[0][0] - DRAWN_ONLY_MARGIN,
        HEADING_Y - DRAWN_ONLY_MARGIN,
        DIVIDERS[2],
        DRAWN_ONLY_BOTTOM,
    ),
];
/// The veils' bottom edge, just above the deck panels' top edge at 627.3.
const DRAWN_ONLY_BOTTOM: f32 = 624.0;
/// The MIC and MASTER veils reach this far left of and above their heading
/// rules.
const DRAWN_ONLY_MARGIN: f32 = 20.0;

/// The power switch's tab behind the top edge, the power lamp under it and the
/// power symbol.
pub(super) const POWER_TAB: Spot = Spot::edges(136.3, 260.7, 230.5, 281.1);
pub(super) const POWER_LAMP: Spot = Spot::edges(180.0, 307.5, 182.6, 317.7);
pub(super) const POWER_SYMBOL: Spot = Spot::new(182.5, 334.5, 16.8, 18.6);

// ── The housing ───────────────────────────────────────────────────────────────

/// SOURCE, BROWSE, TAG LIST, PLAYLIST, SEARCH and MENU, above the screen.
pub(super) const TOP_ROW: [Spot; 6] = [
    Spot::new(1612.3, 101.4, 142.2, 38.4),
    Spot::new(1780.9, 101.4, 142.2, 38.4),
    Spot::new(1949.5, 101.4, 142.2, 38.4),
    Spot::new(2118.4, 101.4, 142.8, 38.4),
    Spot::new(2287.3, 101.4, 142.2, 38.4),
    Spot::new(2455.9, 101.4, 142.2, 38.4),
];
/// The screen's frame and its rounding, and the glass the screen sits in.
pub(super) const SCREEN_FRAME: Spot = Spot::new(2033.2, 505.5, 1149.6, 745.8);
pub(super) const SCREEN_FRAME_ROUNDING: f32 = 3.0;
pub(super) const GLASS: Spot = Spot::new(2034.2, 504.0, 1019.0, 619.3);
/// How far the shared LCD's double border reaches outside the screen, in
/// drawing units: 7 reference units.
pub(super) const LCD_BORDER: f32 = 7.0 / K;
/// The 1280 x 800 screen, centred in the glass at its own aspect, with its
/// border's outer edge on the glass's top and bottom.
pub(super) const LCD: Spot = Spot::new(
    GLASS.x,
    GLASS.y,
    (GLASS.h - 2.0 * LCD_BORDER) * 1.6,
    GLASS.h - 2.0 * LCD_BORDER,
);
/// The picture with View > Extend Screen on: the widest 1280 x 800 picture
/// inside the line of the screen's frame, centred in the frame. It covers the
/// bezel of [`LCD`], which stays where it is.
pub(super) const LCD_EXTENDED: Spot = Spot::new(
    SCREEN_FRAME.x,
    SCREEN_FRAME.y,
    SCREEN_FRAME.w - 2.0,
    (SCREEN_FRAME.w - 2.0) / 1.6,
);

/// The browse pod right of the screen: its outline, the knob's centre and
/// the bezel round the knob, and the radius of the outline's arcs above and
/// below the knob.
pub(super) const POD: Spot = Spot::edges(2617.6, 211.2, 2775.7, 579.3);
pub(super) const BROWSE_KNOB: Spot = Spot::round(2696.9, 394.7, 126.5);
pub(super) const POD_KEY_OUTER_R: f32 = 183.5;
/// LOAD 1-4, and the bar between the two keys of each row.
pub(super) const LOAD: [Spot; 4] = [
    Spot::edges(2632.4, 670.9, 2690.1, 720.8),
    Spot::edges(2703.7, 670.9, 2761.4, 720.8),
    Spot::edges(2632.4, 761.9, 2690.1, 811.8),
    Spot::edges(2703.7, 761.9, 2761.4, 811.8),
];
pub(super) const LOAD_BARS: [Spot; 2] = [
    Spot::edges(2694.6, 670.9, 2699.2, 721.9),
    Spot::edges(2694.6, 761.9, 2699.2, 812.8),
];

// ── The MIC panel ─────────────────────────────────────────────────────────────

pub(super) const MIC_ON: [Spot; 2] = [
    Spot::round(359.8, 403.5, 53.0),
    Spot::round(359.8, 537.1, 53.0),
];
pub(super) const TALK_OVER: Spot = Spot::round(490.1, 470.3, 42.7);
pub(super) const QUANTIZE: Spot = Spot::round(1314.9, 470.3, 42.6);
pub(super) const WAKE_UP: Spot = Spot::new(1314.7, 510.6, 65.4, 15.6);
/// CLIP and SIGNAL for each microphone.
pub(super) const MIC_LEDS: [Spot; 4] = [
    Spot::round(562.7, 393.4, 8.9),
    Spot::round(562.8, 413.6, 8.9),
    Spot::round(562.8, 527.0, 8.9),
    Spot::round(562.8, 547.1, 8.9),
];
/// LEVEL, LOW, MID and HI for each microphone.
pub(super) const MIC_KNOBS: [[Spot; 4]; 2] = [
    [
        Spot::round(661.0, 403.6, 65.8),
        Spot::round(817.5, 403.3, 75.0),
        Spot::round(964.2, 403.3, 75.0),
        Spot::round(1111.0, 403.3, 75.0),
    ],
    [
        Spot::round(661.0, 537.1, 65.8),
        Spot::round(817.5, 537.1, 75.0),
        Spot::round(964.2, 537.1, 75.0),
        Spot::round(1111.0, 537.1, 75.0),
    ],
];
/// The heading rule of the MIC and MASTER panels, as the left and right ends
/// of its two halves, which leave room for the heading.
pub(super) const HEADING_Y: f32 = 322.0;
pub(super) const MIC_RULE: [[f32; 2]; 2] = [[317.5, 716.5], [775.3, 1175.0]];
pub(super) const MASTER_RULE: [[f32; 2]; 2] = [[3028.3, 3260.5], [3371.0, 3603.7]];
/// The upright lines that set off QUANTIZE and the USB slots, from top to
/// bottom.
pub(super) const DIVIDERS: [f32; 3] = [1219.9, 3612.7, 3734.0];
pub(super) const DIVIDER_Y: [f32; 2] = [320.7, 592.5];
/// The lines from each microphone's number to its lamps and on to its LEVEL
/// knob, as left and right ends.
pub(super) const MIC_LEADS: [[f32; 2]; 2] = [[462.1, 537.7], [586.0, 613.0]];
/// The lines that join each microphone's knobs, as left and right ends.
pub(super) const MIC_LINKS: [[f32; 2]; 3] = [[712.3, 759.7], [870.1, 911.0], [1017.1, 1057.9]];
/// The lines from each ON key to PUSH TO TALK between them, as top and
/// bottom ends.
pub(super) const TALK_LINKS: [[f32; 2]; 2] = [[433.0, 454.0], [486.0, 507.6]];

// ── The MASTER panel ──────────────────────────────────────────────────────────

/// LEVEL, LOW, MID, HI and BOOTH LEVEL.
pub(super) const MASTER_KNOBS: [Spot; 5] = [
    Spot::round(3089.4, 403.0, 65.8),
    Spot::round(3229.8, 537.0, 75.0),
    Spot::round(3370.4, 537.0, 75.0),
    Spot::round(3511.0, 537.0, 75.0),
    Spot::round(3675.0, 537.2, 65.8),
];
pub(super) const MASTER_CUE: Spot = Spot::new(3088.6, 536.7, 99.6, 45.0);
/// The master level meter: its frame and the frame's rounding, and its
/// cells: the centres of the first cell and the pitch between cells, the
/// centres of the left and right rows, and a cell's width and height.
pub(super) const MASTER_METER: Spot = Spot::new(3376.0, 403.2, 430.8, 93.6);
pub(super) const MASTER_METER_ROUNDING: f32 = 5.9;
pub(super) const MASTER_METER_CELL_X: Pitch = Pitch::new(3207.6, 32.81);
pub(super) const MASTER_METER_ROWS: [f32; 2] = [375.05, 431.85];
pub(super) const MASTER_METER_CELL: [f32; 2] = [20.4, 6.1];
pub(super) const MASTER_METER_CELL_COUNT: usize = 11;
/// The centre of the USB trident left of each "USB 1" and "USB 2" legend.
pub(super) const USB_SIGNS: [(f32, f32); 2] = [(3811.0, 328.2), (4015.0, 328.2)];
pub(super) const USB_SLOTS: [Spot; 2] = [
    Spot::new(3838.9, 402.9, 90.6, 83.4),
    Spot::new(4043.2, 402.9, 91.2, 83.4),
];
/// The lamp bar under each USB slot, along its outer outline, and how far
/// inside that outline the lamp sits.
pub(super) const USB_LEDS: [Spot; 2] = [
    Spot::new(3839.2, 473.75, 46.4, 8.9),
    Spot::new(4043.4, 473.75, 46.4, 8.9),
];
pub(super) const USB_LED_INSET: f32 = 1.6;
pub(super) const USB_STOPS: [Spot; 2] = [
    Spot::round(3839.2, 537.1, 43.1),
    Spot::round(4043.4, 537.1, 43.1),
];

// ── One deck, at the left deck's positions ────────────────────────────────────

pub(super) const LOOP_IN: Spot = Spot::round(97.3, 741.0, 91.4);
pub(super) const LOOP_OUT: Spot = Spot::round(216.8, 741.0, 91.4);
pub(super) const RELOOP: Spot = Spot::round(359.8, 741.0, 65.6);
/// DECK SELECT: the frame round the pair, the outer outline of each half,
/// and the key near the outer end of each half.
pub(super) const DECK_SELECT_FRAME: Spot = Spot::new(714.7, 740.7, 258.6, 78.6);
pub(super) const DECK_SELECT_HALVES: [Spot; 2] = [
    Spot::edges(591.4, 707.7, 708.2, 774.2),
    Spot::edges(721.5, 707.7, 838.3, 774.2),
];
pub(super) const DECK_SELECT_KEYS: [Spot; 2] = [
    Spot::edges(598.6, 715.0, 676.4, 766.9),
    Spot::edges(753.3, 715.0, 831.1, 766.9),
];
pub(super) const CALL_PREV: Spot = Spot::round(1012.5, 741.0, 45.0);
pub(super) const CALL_NEXT: Spot = Spot::round(1111.0, 741.0, 45.0);
pub(super) const DELETE: Spot = Spot::round(1221.1, 741.0, 64.7);
pub(super) const MEMORY: Spot = Spot::round(1314.9, 741.0, 45.0);
/// The lines that join the top row's round keys: IN to OUT to RELOOP/EXIT,
/// and the CALL keys to DELETE and MEMORY, as left and right ends.
pub(super) const TOP_ROW_LINKS: [[f32; 2]; 5] = [
    [147.5, 166.6],
    [267.1, 321.7],
    [1039.3, 1083.1],
    [1138.3, 1184.0],
    [1258.0, 1287.9],
];
pub(super) const VINYL_SPEED_ADJUST: Spot = Spot::round(1314.9, 867.5, 45.0);

pub(super) const LOOP_4: Spot = Spot::round(97.3, 867.5, 65.6);
pub(super) const LOOP_8: Spot = Spot::round(216.8, 867.5, 65.6);
pub(super) const JUMP_PREV: Spot = Spot::new(97.0, 993.9, 73.2, 47.4);
pub(super) const JUMP_NEXT: Spot = Spot::new(216.4, 993.9, 73.2, 47.4);
/// JOG MODE, SLIP REV and SHIFT sit in a housing each. These spots are the
/// housings' outer outlines.
pub(super) const JOG_MODE: Spot = Spot::new(1314.9, 994.1, 104.5, 67.1);
pub(super) const BEAT_SYNC: Spot = Spot::round(1277.2, 1120.2, 50.4);
pub(super) const MASTER: Spot = Spot::round(1352.2, 1120.2, 50.4);
pub(super) const KEY_SYNC: Spot = Spot::new(1314.7, 1204.8, 91.8, 36.0);
/// The frame round BEAT SYNC, MASTER and KEY SYNC.
pub(super) const INST_DOUBLES: Spot = Spot::edges(1243.3, 1083.0, 1385.8, 1232.1);
pub(super) const SLIP: Spot = Spot::round(97.3, 1176.9, 45.0);
pub(super) const SLIP_REVERSE: Spot = Spot::new(97.25, 1341.0, 104.5, 67.1);
pub(super) const TEMPO_RANGE: Spot = Spot::round(1314.9, 1507.4, 45.0);
pub(super) const MASTER_TEMPO: Spot = Spot::round(1314.9, 1612.9, 45.0);
pub(super) const SHIFT: Spot = Spot::new(157.05, 1580.05, 104.5, 67.1);
/// TRACK SEARCH and SEARCH. Each pair sits in a frame.
pub(super) const TRACK_PREV: Spot = Spot::round(119.5, 1711.3, 53.9);
pub(super) const TRACK_NEXT: Spot = Spot::round(194.5, 1711.3, 53.9);
pub(super) const SEARCH_PREV: Spot = Spot::round(119.5, 1823.8, 53.9);
pub(super) const SEARCH_NEXT: Spot = Spot::round(194.5, 1823.8, 53.9);
pub(super) const SEARCH_FRAMES: [Spot; 2] = [
    Spot::new(156.7, 1711.2, 156.6, 81.6),
    Spot::new(156.7, 1823.4, 156.6, 81.6),
];
pub(super) const CUE: Spot = Spot::round(157.0, 1997.3, 170.2);
pub(super) const PLAY: Spot = Spot::round(157.0, 2212.7, 170.2);
pub(super) const TEMPO_RESET: Spot = Spot::round(1155.5, 1983.2, 64.7);
/// The lamp beside TEMPO RESET.
pub(super) const TEMPO_LED: Spot = Spot::new(1216.3, 1983.0, 28.2, 12.0);

/// The tempo fader: its frame, its slot, and its cap at the centre detent.
pub(super) const TEMPO_FRAME: Spot = Spot::new(1314.4, 1982.7, 116.4, 604.2);
pub(super) const TEMPO_SLOT: Spot = Spot::new(1314.9, 1983.2, 9.4, 498.8);
pub(super) const TEMPO_CAP: Spot = Spot::new(1314.9, 1983.2, 84.4, 93.8);
/// How far the cap's centre travels, end to end.
pub(super) const TEMPO_TRAVEL: f32 = 405.0;
/// The dotted scale left of the fader, from its top dot to its bottom dot.
pub(super) const TEMPO_SCALE_X: f32 = 1244.2;
pub(super) const TEMPO_SCALE_Y: [f32; 2] = [1767.3, 2198.4];
pub(super) const TEMPO_SCALE_DOTS: usize = 47;

/// The pad mode keys, the boxes of their second functions under them, and
/// the eight pads in two rows of four.
pub(super) const PAD_MODES: [Spot; 4] = [
    Spot::new(489.4, 1926.6, 129.6, 36.0),
    Spot::new(639.4, 1926.6, 129.6, 36.0),
    Spot::new(789.4, 1926.6, 129.6, 36.0),
    Spot::new(939.4, 1926.6, 129.6, 36.0),
];
pub(super) const PAD_MODES_SHIFT: [Spot; 4] = [
    Spot::new(489.7, 1960.2, 124.2, 19.2),
    Spot::new(640.6, 1960.2, 124.8, 19.2),
    Spot::new(789.1, 1960.2, 124.2, 19.2),
    Spot::new(939.7, 1960.2, 124.2, 19.2),
];
pub(super) const PAD_COLUMNS: [f32; 4] = [489.8, 639.8, 789.6, 939.6];
pub(super) const PAD_ROWS: [f32; 2] = [2062.9, 2212.9];
/// The rule over the pad mode keys and the rule under the pads.
pub(super) const PAD_MODE_RULE: SplitRule = SplitRule {
    y: 1886.7,
    halves: [[424.9, 659.0], [779.0, 1004.5]],
};
pub(super) const HOT_CUE_RULE: SplitRule = SplitRule {
    y: 2300.1,
    halves: [[424.3, 641.9], [788.5, 1006.3]],
};
pub(super) const PAD_SIZE: f32 = 130.2;

/// The jog wheel, to its outer edge.
pub(super) const JOG: Spot = Spot::round(714.9, 1341.0, 1038.8);

/// Boxed legends of a deck: IN ADJUST, OUT ADJUST, 1/2X, 2X, VALUE and REV.
/// The first four are filled.
pub(super) const DECK_TAGS: [(Spot, &str, bool); 6] = [
    (Spot::new(95.8, 804.3, 80.4, 17.4), "IN ADJUST", true),
    (Spot::new(215.5, 804.3, 94.2, 17.4), "OUT ADJUST", true),
    (Spot::new(96.1, 917.7, 37.8, 17.4), "1/2X", true),
    (Spot::new(215.5, 917.7, 37.8, 17.4), "2X", true),
    (Spot::new(157.4, 1037.2, 58.1, 18.8), "VALUE", false),
    (Spot::new(97.1, 1394.4, 49.2, 18.8), "REV", false),
];

// ── The mixer ─────────────────────────────────────────────────────────────────

/// The channel strips, left to right. They carry decks 3, 1, 2 and 4.
pub(super) const CHANNEL_X: [f32; 4] = [1732.2, 1933.8, 2135.4, 2337.0];
pub(super) const CHANNEL_PITCH: f32 = 201.6;
pub(super) const CHANNEL_NUMBERS: [&str; 4] = ["3", "1", "2", "4"];
/// TRIM, HI, MID and LOW of channel 0; the other channels share the rows.
pub(super) const CHANNEL_KNOBS: [Spot; 4] = [
    Spot::round(1732.2, 985.0, 65.8),
    Spot::round(1732.1, 1123.5, 75.0),
    Spot::round(1732.1, 1266.5, 75.0),
    Spot::round(1732.1, 1409.3, 75.0),
];
pub(super) const CHANNEL_COLOR: Spot = Spot::round(1732.1, 1589.9, 82.9);
pub(super) const CHANNEL_CUE: Spot = Spot::edges(1683.8, 1684.6, 1780.4, 1729.6);
pub(super) const CHANNEL_FADER_SLOT: Spot = Spot::new(1732.1, 1929.8, 14.1, 201.6);
pub(super) const CHANNEL_FADER_CAP: Spot = Spot::new(1732.1, 2051.7, 97.5, 42.2);
/// The white band across the channel fader's cap.
pub(super) const CHANNEL_FADER_BAND: (f32, f32) = (94.1, 7.3);
/// The channel number printed between CUE and the fader: the y of its
/// centre and its height.
pub(super) const CHANNEL_NUMBER: (f32, f32) = (1778.4, 34.8);
/// The level meter left of the EQ knobs: its frame and the frame's
/// rounding, its segments' offset from the channel's centre, the tops of its
/// first and last segments, and a segment's size.
pub(super) const METER_FRAME: Spot = Spot::edges(1637.9, 1086.7, 1657.6, 1446.2);
pub(super) const METER_FRAME_ROUNDING: f32 = 2.8;
pub(super) const METER_DX: f32 = -84.55;
pub(super) const METER_Y: [f32; 2] = [1103.45, 1408.05];
pub(super) const METER_SEGMENT: (f32, f32) = (6.6, 20.4);
pub(super) const METER_SEGMENTS: usize = 11;
/// The fader scale's ticks: the top tick and the pitch between ticks, and
/// where each half starts and ends, measured from the strip's centre. The
/// end ticks are wider than the others.
pub(super) const FADER_TICK_COUNT: usize = 11;
pub(super) const FADER_TICK_Y: Pitch = Pitch::new(1845.35, 20.63);
pub(super) const FADER_TICK_SPAN: [f32; 2] = [4.7, 65.6];
pub(super) const FADER_TICK_WIDTHS: (f32, f32) = (1.4, 2.3);
/// The crossfader scale's ticks: the first tick and the pitch between them,
/// and the tops and bottoms of the halves above and below the slot. The end
/// and centre ticks are wider than the others.
pub(super) const CROSSFADER_TICK_COUNT: usize = 11;
pub(super) const CROSSFADER_TICK_X: Pitch = Pitch::new(1931.3, 20.62);
pub(super) const CROSSFADER_TICK_HALVES: [[f32; 2]; 2] = [[2182.0, 2234.0], [2243.4, 2295.4]];
pub(super) const CROSSFADER_TICK_WIDTHS: (f32, f32) = (1.7, 2.6);

/// The column lines of the mixer: the left and right edges of the channel
/// block and the lines between channels.
pub(super) const MIXER_COLUMNS: [f32; 2] = [1630.3, 2437.9];
pub(super) const CHANNEL_DIVIDERS: [f32; 3] = [1832.5, 2034.1, 2235.7];
/// The rows that divide the mixer: under the MIXER SETTINGS key, under the
/// EQ section, and above HEADPHONES and CUE.
pub(super) const SOUND_COLOR_TOP: f32 = 1134.3;
pub(super) const EQ_BOTTOM: f32 = 1491.9;
pub(super) const CUE_ROW_TOP: f32 = 1667.4;
pub(super) const MIXER_LINES_TOP: f32 = 927.9;
pub(super) const MIXER_LINES_BOTTOM: f32 = 2181.3;

pub(super) const MIXER_SETTINGS: Spot = Spot::edges(1484.8, 998.4, 1557.5, 1041.3);
/// SPACE, DUB ECHO, CRUSH, SWEEP, NOISE and FILTER.
pub(super) const SOUND_COLOR_KEYS: [Spot; 6] = [
    Spot::new(1475.2, 1263.9, 73.2, 43.8),
    Spot::new(1566.4, 1263.9, 73.2, 43.8),
    Spot::new(1475.2, 1359.9, 73.2, 43.8),
    Spot::new(1566.4, 1359.9, 73.2, 43.8),
    Spot::new(1475.2, 1455.9, 73.2, 43.8),
    Spot::new(1566.4, 1455.9, 73.2, 43.8),
];
pub(super) const PARAMETER: Spot = Spot::round(1521.3, 1590.0, 75.0);
pub(super) const LINK_CUE: Spot = Spot::new(1520.8, 1749.9, 73.2, 43.8);
pub(super) const HEADPHONES_MIX: Spot = Spot::round(1521.3, 1870.7, 75.0);
pub(super) const HEADPHONES_LEVEL: Spot = Spot::round(1521.3, 2034.8, 74.9);

/// The crossfader's slot, and its cap at the A end.
pub(super) const CROSSFADER_SLOT: Spot = Spot::new(2061.4, 2238.7, 204.8, 14.1);
pub(super) const CROSSFADER_CAP: Spot = Spot::new(1931.3, 2238.7, 55.3, 97.5);
/// The white band along the crossfader's cap.
pub(super) const CROSSFADER_BAND: (f32, f32) = (9.4, 91.0);

// ── BEAT FX and X-PAD ─────────────────────────────────────────────────────────

/// The box round BEAT FX and X-PAD, and the box under it round the rest.
pub(super) const BEAT_FX_BOX: Spot = Spot::edges(2448.1, 903.9, 2783.0, 1273.5);
pub(super) const FX_BOX_TOP: f32 = 1277.1;
/// The X-PAD strip's outline.
pub(super) const X_PAD: Spot = Spot::new(2615.5, 1021.8, 318.6, 75.6);
/// The beat lamps along the strip's top: the groups, each of
/// [`X_PAD_GROUP_LAMPS`] lamps, with the centre of the first group's first
/// lamp and the pitch between groups; the pitch between lamps in a group; and
/// the y of the lamps' centres.
pub(super) const X_PAD_GROUPS: Pitch = Pitch::new(2485.65, 44.52);
pub(super) const X_PAD_GROUP_COUNT: usize = 6;
pub(super) const X_PAD_GROUP_LAMPS: usize = 9;
pub(super) const X_PAD_LAMP_PITCH: f32 = 4.6875;
pub(super) const X_PAD_LAMP_Y: f32 = 1000.65;
pub(super) const BEAT_PREV: Spot = Spot::new(2534.8, 1133.4, 81.6, 39.6);
pub(super) const BEAT_NEXT: Spot = Spot::new(2696.2, 1133.4, 81.6, 39.6);
pub(super) const AUTO_TAP: Spot = Spot::round(2524.8, 1227.5, 44.0);
pub(super) const TAP: Spot = Spot::new(2615.5, 1215.0, 77.4, 76.8);
pub(super) const FX_QUANTIZE: Spot = Spot::round(2706.7, 1227.5, 44.1);
/// FX FREQUENCY LOW, MID and HI.
pub(super) const FX_FREQUENCY: [Spot; 3] = [
    Spot::new(2524.0, 1332.3, 69.6, 47.4),
    Spot::new(2615.2, 1332.3, 69.6, 47.4),
    Spot::new(2707.0, 1332.3, 69.6, 47.4),
];
pub(super) const FX_SELECT: Spot = Spot::round(2615.6, 1498.5, 75.0);
/// CH SELECT: the channels 3, 1, 2 and 4, then MIC, CF.A, CF.B and MST.
pub(super) const CH_SELECT: [Spot; 8] = [
    Spot::new(2502.7, 1663.2, 54.6, 36.0),
    Spot::new(2577.7, 1663.2, 54.6, 36.0),
    Spot::new(2652.7, 1663.2, 54.6, 36.0),
    Spot::new(2727.7, 1663.2, 54.6, 36.0),
    Spot::new(2502.7, 1750.2, 54.6, 36.0),
    Spot::new(2577.7, 1750.2, 54.6, 36.0),
    Spot::new(2652.7, 1750.2, 54.6, 36.0),
    Spot::new(2727.7, 1750.2, 54.6, 36.0),
];
pub(super) const FX_TIME: Spot = Spot::round(2615.7, 1870.7, 75.0);
pub(super) const FX_LEVEL: Spot = Spot::round(2615.8, 2034.8, 75.0);
pub(super) const FX_ON: Spot = Spot::round(2615.5, 2212.5, 113.4);
