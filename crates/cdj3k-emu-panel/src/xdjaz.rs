//! XDJ-AZ.
//!
//! The XDJ-AZ is a two-deck all-in-one unit. Its panel reaches the app over
//! four SPI buses, each carrying a 128-byte frame that the app reads as 152
//! bytes:
//!
//! | Slot | Bus      | Carries                                         | CRC at |
//! |------|----------|-------------------------------------------------|--------|
//! | 0    | spi1.0   | "erp": both decks' buttons and pads, pad LEDs    | 28     |
//! | 1    | spi2.0   | deck 2: jog wheel and tempo fader               | 38     |
//! | 2    | spi3.0   | mixer: panel buttons, browse knob, mixer controls | 96   |
//! | 3    | spi5.0   | deck 1: jog wheel and tempo fader               | 38     |
//!
//! On the control socket a frame is the four bus frames in slot order, each
//! [`BUS_LEN`] bytes, in both directions. A [`FrameBit`] for this model is an
//! offset in that whole frame ([`at`] builds one). Each bus CRC is
//! CRC-16/X-25 over the bytes before it, little-endian; the guest module
//! stamps it again per bus.
//!
//! The emulator's own fields sit in the erp slot past its 128 bytes: the touch
//! words at [`TOUCH_AT`] and the power flag at [`POWER_FLAG`]. The guest
//! clears them before the app reads the frame.
//!
//! # Panel frame
//!
//! Words are 16-bit little-endian. Deck 1 (left) is slot 3 and deck 2 (right)
//! is slot 1.
//!
//! | Bus   | Bytes      | Field |
//! |-------|------------|-------|
//! | erp   | 8-14       | The left deck's buttons, its pad mode buttons (13) and its pads (14). The right deck's are 8 bytes later. |
//! | erp   | 10, 24     | QUANTIZE (byte 10 bit 0), USB STOP 1 and USB STOP 2 (byte 24 bits 1 and 2), one each for the unit. Byte 24 bit 0 marks an event frame and stays set. |
//! | deck  | 9          | The jog's touch byte. |
//! | deck  | 10-11      | The jog's position. The encoder counts [`JOG_TICKS_PER_REV`] a turn, the CDJ-3000's count; the XDJ-AZ's is not measured. |
//! | deck  | 12-13      | The jog's period: microseconds between two position counts. |
//! | deck  | 16-17      | The tempo fader: 11 at the top, 517 at the centre detent, 1023 at the bottom. |
//! | mixer | 6          | The press latch (see [`LATCH_AT`]). |
//! | mixer | 24, 31-33  | MIXER SETTINGS (byte 24), the browse knob's push and the panel buttons. |
//! | mixer | 34         | The browse knob's counter (see [`KNOB_AT`]). |
//! | mixer | 10-16, 36-65, 78 | The analog mixer controls, 10 bits each: a high byte, and two low bits packed four to a byte (see docs/subucom.md). |
//!
//! # Lamp frame
//!
//! The erp write carries the decks' lamps:
//!
//! | Bytes      | Lamps |
//! |------------|-------|
//! | 0x08-0x0c  | 2-bit levels: 0 off, 1 dim, 2 on. The deck blinks a lamp by alternating levels. |
//! | 0x0c       | DECK SELECT: bits 0-1 the deck 1 or 2 key, bits 2-3 the deck 3 or 4 key. Off while decks 3 and 4 are unavailable (PRO DJ LINK on), dim while the key's deck is available, on while it is selected. |
//! | 0x0a, 0x0b | The unit's QUANTIZE (0x0a bits 2-3), USB 1 (0x0b bits 4-5) and USB 2 (0x0b bits 6-7), in the left deck's bytes only. |
//! | 0x0e + 4j  | Pad mode button j (HOT CUE, BEAT LOOP, SLIP LOOP, BEAT JUMP): red, green, blue. |
//! | 0x1e + 4k  | Pad k: red, green, blue. |
//! | 0x78       | CRC-16/X-25 over the bytes before it. |
//!
//! The right deck's lamps are [`MOSI_DECK2_STRIDE`] bytes later. The colour
//! bytes are linear light: the deck dims a lamp by scaling all three bytes by
//! one factor.
//!
//! The mixer write carries the browse keys' lamps, as 2-bit levels:
//!
//! | Byte | Bits | Lamp     |
//! |------|------|----------|
//! | 0x1a | 6-7  | SOURCE   |
//! | 0x1a | 4-5  | BROWSE   |
//! | 0x1a | 2-3  | TAG LIST |
//! | 0x1a | 0-1  | PLAYLIST |
//! | 0x1b | 6-7  | SEARCH   |
//! | 0x1b | 4-5  | MENU     |
//! | 0x1b | 0-1  | The browse knob's ring, off while the knob is pushed |
//! | 0x1c | 6-7, 4-5, 2-3, 0-1 | LOAD 1, 2, 3 and 4. LOAD 3 and 4 are off while decks 3 and 4 are unavailable. |
//!
//! USB 2's bits and the order of LOAD 3 and LOAD 4 are not confirmed.

pub mod jog_display;

use crate::button::Btn;
use crate::cdj3k;
use crate::frame::FrameBit;
use crate::lamp::Lamp;
use crate::miso_frame::{
    self, jog_period, JogState, MisoCodec, PanelState, JOG_PERIOD_STOPPED, JOG_TICKS_PER_REV,
    ROTARY_IDLE,
};
use crate::mosi_frame::{LampState, LedProfile, LedProfiles, MosiCodec, StepLed, PRIMARY_DIES};
use crate::spec::{Controls, JogBrake, ModelSpec, TouchSpace};

/// One bus frame on the control socket: the 128 bytes the panel sends, padded
/// to the 152 the app reads.
pub const BUS_LEN: usize = 152;
/// The bytes of a bus frame the panel fills.
const PAYLOAD_LEN: usize = 128;
/// Four bus frames.
pub const FRAME_LEN: usize = 4 * BUS_LEN;

/// Slot of the erp bus (spi1.0).
pub const SLOT_ERP: usize = 0;
/// Slot of deck 2's bus (spi2.0).
pub const SLOT_DECK2: usize = 1;
/// Slot of the mixer bus (spi3.0).
pub const SLOT_MIXER: usize = 2;
/// Slot of deck 1's bus (spi5.0).
pub const SLOT_DECK1: usize = 3;
/// Where each slot's CRC sits in its bus frame.
pub const CRC_AT: [usize; 4] = [28, 38, 96, 38];

/// The offset of byte `byte` of slot `slot` in the whole frame.
pub const fn at(slot: usize, byte: usize) -> usize {
    slot * BUS_LEN + byte
}

/// LCD touch, X then Y, 16-bit little-endian, in screen pixels with
/// [`TOUCH_DOWN`](crate::TOUCH_DOWN) in the X word. It sits in the erp
/// slot's padding.
pub const TOUCH_AT: usize = at(SLOT_ERP, 128);
/// The emulator's power flag, set while the unit is on. It sits in the erp
/// slot's padding.
pub const POWER_FLAG: FrameBit = (at(SLOT_ERP, 132), 0x80);

const fn pad(src: &[u8]) -> [u8; PAYLOAD_LEN] {
    let mut f = [0u8; PAYLOAD_LEN];
    let mut i = 0;
    while i < src.len() {
        f[i] = src[i];
        i += 1;
    }
    f
}

/// The erp bus at rest. Bit 0 of byte 24 marks an event frame.
const ERP_IDLE: [u8; PAYLOAD_LEN] = pad(&[
    0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 57, 72,
]);

/// Deck 2's bus at rest.
const DECK2_IDLE: [u8; PAYLOAD_LEN] = pad(&[
    2, 1, 0, 0, 0, 0, 83, 0, 0, 0, 0, 0, 255, 255, 0, 0, 117, 2, 6, 2, 205, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 38, 1,
]);

/// The mixer bus at rest. Byte 6 is the press latch (0x08 idle) and byte 34
/// the browse knob's 8-bit counter, which starts at 128. The CRC bytes are the
/// ones for a counter of 1.
pub const MIXER_IDLE: [u8; PAYLOAD_LEN] = pad(&[
    3, 1, 2, 1, 1, 1, 8, 0, 0, 0, 0, 0, 0, 0, 0, 124, 2, 0, 0, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 255,
    0, 0, 0, 0, 128, 0, 123, 128, 128, 128, 64, 123, 128, 128, 128, 0, 128, 128, 128, 128, 192,
    128, 128, 128, 128, 0, 0, 128, 128, 128, 0, 128, 128, 128, 128, 0, 128, 128, 128, 42, 2, 255,
    0, 128, 0, 192, 128, 121, 128, 0, 0, 0, 0, 0, 1, 0, 10, 0, 176, 4, 244, 1, 0, 88, 0, 0, 82, 17,
]);

/// Deck 1's bus at rest.
const DECK1_IDLE: [u8; PAYLOAD_LEN] = pad(&[
    2, 1, 0, 0, 0, 0, 68, 0, 0, 0, 104, 0, 255, 255, 0, 0, 70, 2, 5, 2, 194, 0, 105, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 142, 134,
]);

/// The whole frame at rest, CRCs not stamped, power flag set.
pub const IDLE: [u8; FRAME_LEN] = {
    let mut f = [0u8; FRAME_LEN];
    let slots = [ERP_IDLE, DECK2_IDLE, MIXER_IDLE, DECK1_IDLE];
    let mut s = 0;
    while s < 4 {
        let mut i = 0;
        while i < PAYLOAD_LEN {
            f[at(s, i)] = slots[s][i];
            i += 1;
        }
        s += 1;
    }
    f[POWER_FLAG.0] |= POWER_FLAG.1;
    f
};

/// Stamp every bus CRC.
pub fn stamp_crcs(f: &mut [u8]) {
    for (slot, crc_at) in CRC_AT.into_iter().enumerate() {
        let bus = &mut f[at(slot, 0)..at(slot, BUS_LEN)];
        miso_frame::stamp_crc(bus, crc_at, false);
    }
}

// ── Buttons ─────────────────────────────────────────────────────────────────

/// A bit of the erp bus.
const fn erp(byte: usize, mask: u8) -> FrameBit {
    (at(SLOT_ERP, byte), mask)
}

/// A bit of the mixer bus.
const fn mixer(byte: usize, mask: u8) -> FrameBit {
    (at(SLOT_MIXER, byte), mask)
}

/// The right deck's buttons sit this many bytes after the left deck's on the
/// erp bus.
const ERP_DECK2_STRIDE: usize = 8;

/// The left deck's buttons on the erp bus. [`Btn::BeatloopHalf`] and
/// [`Btn::Beatloop2x`] are the 4-beat and 8-beat loop buttons, and
/// [`Btn::HotA`] to [`Btn::HotH`] are pads 1 to 8.
const DECK_BUTTONS: &[(Btn, FrameBit)] = &[
    (Btn::Slip, erp(8, 0x04)),
    (Btn::BeatSync, erp(8, 0x02)),
    (Btn::MasterTempo, erp(8, 0x08)),
    (Btn::Master, erp(8, 0x10)),
    (Btn::LoopOut, erp(8, 0x20)),
    (Btn::LoopIn, erp(8, 0x40)),
    (Btn::SlipReverse, erp(8, 0x80)),
    (Btn::KeySync, erp(9, 0x02)),
    (Btn::TempoReset, erp(9, 0x04)),
    (Btn::Reloop, erp(9, 0x08)),
    (Btn::TempoRange, erp(9, 0x10)),
    (Btn::BeatjumpNext, erp(9, 0x20)),
    (Btn::BeatjumpPrev, erp(9, 0x40)),
    (Btn::Shift, erp(9, 0x80)),
    (Btn::Play, erp(10, 0x02)),
    (Btn::Cue, erp(10, 0x04)),
    (Btn::SearchNext, erp(11, 0x01)),
    (Btn::SearchPrev, erp(11, 0x02)),
    (Btn::TrackNext, erp(11, 0x04)),
    (Btn::TrackPrev, erp(11, 0x08)),
    (Btn::VinylSpeedAdjust, erp(12, 0x01)),
    (Btn::JogMode, erp(12, 0x02)),
    (Btn::BeatloopHalf, erp(12, 0x04)),
    (Btn::Beatloop2x, erp(12, 0x08)),
    (Btn::CallNext, erp(12, 0x10)),
    (Btn::CallPrev, erp(12, 0x20)),
    (Btn::Delete, erp(12, 0x40)),
    (Btn::Memory, erp(12, 0x80)),
    (Btn::PadHotCue, erp(13, 0x01)),
    (Btn::PadBeatLoop, erp(13, 0x02)),
    (Btn::PadSlipLoop, erp(13, 0x04)),
    (Btn::PadBeatJump, erp(13, 0x08)),
    (Btn::HotA, erp(14, 0x01)),
    (Btn::HotB, erp(14, 0x02)),
    (Btn::HotC, erp(14, 0x04)),
    (Btn::HotD, erp(14, 0x08)),
    (Btn::HotE, erp(14, 0x10)),
    (Btn::HotF, erp(14, 0x20)),
    (Btn::HotG, erp(14, 0x40)),
    (Btn::HotH, erp(14, 0x80)),
];

/// Each deck's DECK SELECT pair, left button first: decks 3 and 1 on the left
/// deck, decks 2 and 4 on the right deck. The two decks wire the pair the
/// other way round.
const DECK_SELECT: [[FrameBit; 2]; 2] = [
    [erp(9, 0x01), erp(8, 0x01)],
    [
        erp(8 + ERP_DECK2_STRIDE, 0x01),
        erp(9 + ERP_DECK2_STRIDE, 0x01),
    ],
];

/// The buttons of the whole unit, the same for both decks. Each mixer-bus
/// button here also pulls the press latch ([`LATCH_AT`]).
const UNIT_BUTTONS: &[(Btn, FrameBit)] = &[
    (Btn::Quantize, erp(10, 0x01)),
    (Btn::UsbStop, erp(24, 0x02)),
    (Btn::Usb2Stop, erp(24, 0x04)),
    (Btn::MixerSettings, mixer(0x18, 0x10)),
    (Btn::RotaryPress, mixer(31, 0x01)),
    (Btn::Menu, mixer(32, 0x04)),
    (Btn::SearchMenu, mixer(32, 0x08)),
    (Btn::Playlist, mixer(32, 0x10)),
    (Btn::TagList, mixer(32, 0x20)),
    (Btn::Browse, mixer(32, 0x40)),
    (Btn::Source, mixer(32, 0x80)),
    (Btn::Load4, mixer(33, 0x01)),
    (Btn::Load3, mixer(33, 0x02)),
    (Btn::Load2, mixer(33, 0x04)),
    (Btn::Load1, mixer(33, 0x08)),
    (Btn::Shortcut, mixer(33, 0x10)),
    (Btn::TrackFilter, mixer(33, 0x20)),
    (Btn::TagTrack, mixer(33, 0x40)),
    (Btn::Back, mixer(33, 0x80)),
];

/// Whether `bit` holds a mixer-bus button, which pulls the press latch while
/// it is down.
fn pulls_latch((byte, mask): FrameBit) -> bool {
    byte / BUS_LEN == SLOT_MIXER
        && UNIT_BUTTONS
            .iter()
            .any(|&(_, (b, m))| b == byte && m & mask != 0)
}

// ── Mixer bus ───────────────────────────────────────────────────────────────

/// The press latch: 0x08 at rest, and 0x00 while a panel button, the browse
/// knob's push or MIXER SETTINGS is down.
pub const LATCH_AT: usize = at(SLOT_MIXER, 6);
/// The press latch while a button is down.
const LATCH_PRESSED: u8 = 0x00;
/// The latch bit that also toggles with each detent of the browse knob.
const LATCH_STROBE: u8 = 0x08;

/// The browse knob's counter, one count per detent, 128 at rest. The deck
/// reads a turn as the plain difference between two frames.
pub const KNOB_AT: usize = at(SLOT_MIXER, 34);

/// Writes the browse knob for the UI's counter `rotary`: the knob's counter
/// is 128 plus the detents since [`ROTARY_IDLE`], and the latch's strobe bit
/// is clear after an odd number of them. The 8-bit counter wraps after 127
/// detents in one direction, which the deck reads as a long turn the other
/// way.
fn put_knob(f: &mut [u8], rotary: u16) {
    let detents = rotary.wrapping_sub(ROTARY_IDLE);
    f[KNOB_AT] = IDLE[KNOB_AT].wrapping_add(detents as u8);
    miso_frame::set_bit(f, (LATCH_AT, LATCH_STROBE), detents & 1 == 0);
}

/// A 10-bit mixer control: its high byte, and the byte and shift of its two
/// low bits, in the mixer bus.
type MixerControl = (usize, usize, u32);

/// The controls the encoder sets to [`MIXER_MIDDLE`] so that a loaded deck
/// is heard: channel faders 1-4, the crossfader, the master LEVEL and the four
/// TRIM knobs. The idle frame has the faders and the master LEVEL down.
const MIXER_AT_MIDDLE: [MixerControl; 10] = [
    (0x0a, 0x0e, 6),
    (0x0b, 0x0e, 4),
    (0x0c, 0x0e, 2),
    (0x0d, 0x0e, 0),
    (0x0f, 0x10, 0),
    (0x38, 0x3c, 6),
    (0x24, 0x28, 6),
    (0x29, 0x2d, 6),
    (0x2e, 0x32, 6),
    (0x33, 0x37, 6),
];

/// The middle of a mixer control's travel.
pub const MIXER_MIDDLE: u16 = 512;

/// Writes `value` (0..=1023) to a 10-bit mixer control, leaving the other
/// controls' low bits alone.
fn put_mixer(f: &mut [u8], (hi, lo, shift): MixerControl, value: u16) {
    let value = value.min(1023);
    f[at(SLOT_MIXER, hi)] = (value >> 2) as u8;
    let lo = at(SLOT_MIXER, lo);
    f[lo] = (f[lo] & !(0x03 << shift)) | (((value & 0x03) as u8) << shift);
}

// ── Deck buses ──────────────────────────────────────────────────────────────

/// Where a deck bus keeps the jog and the tempo fader.
const JOG_TOUCH_AT: usize = 9;
const JOG_POS_AT: usize = 10;
const JOG_PERIOD_AT: usize = 12;
const TEMPO_AT: usize = 16;

/// The jog's touch byte: a hand on the platter, the platter held or turning,
/// and the turn going forward.
const JOG_HELD: u8 = 0x03;
const JOG_TURNING: u8 = 0x08;
const JOG_FORWARD: u8 = 0x04;

/// The period word for a platter turning at `rps` turns a second. A hand turn
/// reads about 450. The word is never 0, which reads as an infinitely fast
/// turn.
fn deck_jog_period(rps: f32) -> u16 {
    jog_period(rps, JOG_TICKS_PER_REV).max(1)
}

/// The jog's touch byte. A held platter reads 0x0F turning forward and 0x0B
/// turning backward, and a released, still platter reads 0. A held platter
/// that is still reads 0x0F, with the stopped period. A platter turning
/// untouched reads 0x0C forward and 0x08 backward; these two values are not
/// measured.
fn jog_touch(jog: &JogState) -> u8 {
    let turning = deck_jog_period(jog.rps) != JOG_PERIOD_STOPPED;
    if !jog.touched && !turning {
        return 0;
    }
    let held = if jog.touched { JOG_HELD } else { 0 };
    let forward = if turning && jog.rps < 0.0 {
        0
    } else {
        JOG_FORWARD
    };
    held | JOG_TURNING | forward
}

/// The tempo fader's raw value at the top of its travel and at the bottom.
/// Pulling the fader down raises the tempo: on the 10 % range the deck reads
/// `(raw - 517) / 49.8` percent, 517 being the centre detent.
const TEMPO_TOP: u16 = 11;
const TEMPO_BOTTOM: u16 = 1023;

/// The tempo fader's raw value for travel `0.0..=1.0` from the top.
fn tempo_raw(travel: f32) -> u16 {
    let span = f32::from(TEMPO_BOTTOM - TEMPO_TOP);
    TEMPO_TOP + (travel.clamp(0.0, 1.0) * span).round() as u16
}

/// Writes the jog and the tempo fader of the deck in `slot`. The position
/// counts from the slot's idle position, so a platter at rest leaves it as
/// the idle frame has it.
fn put_deck(f: &mut [u8], slot: usize, jog: &JogState, tempo: f32) {
    let o = at(slot, 0);
    let idle_pos = u16::from_le_bytes([IDLE[o + JOG_POS_AT], IDLE[o + JOG_POS_AT + 1]]);
    let ticks = (jog.revs * JOG_TICKS_PER_REV).floor().rem_euclid(65536.0) as u16;
    f[o + JOG_TOUCH_AT] = jog_touch(jog);
    miso_frame::put_le(f, o + JOG_POS_AT, idle_pos.wrapping_add(ticks));
    miso_frame::put_le(f, o + JOG_PERIOD_AT, deck_jog_period(jog.rps));
    miso_frame::put_le(f, o + TEMPO_AT, tempo_raw(tempo));
}

// ── Encoder ─────────────────────────────────────────────────────────────────

/// The XDJ-AZ's MISO encoder. It starts from [`IDLE`], with the channel
/// faders, crossfader, master LEVEL and TRIM knobs at [`MIXER_MIDDLE`] so
/// that a loaded deck is heard.
#[derive(Debug)]
pub struct Miso;

impl MisoCodec for Miso {
    fn button(&self, btn: Btn) -> Option<FrameBit> {
        self.deck_button(0, btn)
    }

    fn deck_button(&self, deck: usize, btn: Btn) -> Option<FrameBit> {
        if deck > 1 {
            return None;
        }
        if let Some(&(_, bit)) = UNIT_BUTTONS.iter().find(|(b, _)| *b == btn) {
            return Some(bit);
        }
        match btn {
            Btn::DeckSelectLeft => Some(DECK_SELECT[deck][0]),
            Btn::DeckSelectRight => Some(DECK_SELECT[deck][1]),
            _ => {
                let &(_, (byte, mask)) = DECK_BUTTONS.iter().find(|(b, _)| *b == btn)?;
                Some((byte + deck * ERP_DECK2_STRIDE, mask))
            }
        }
    }

    fn frame_len(&self) -> usize {
        FRAME_LEN
    }

    fn encode(&self, state: &PanelState) -> Vec<u8> {
        let mut f = IDLE.to_vec();
        for control in MIXER_AT_MIDDLE {
            put_mixer(&mut f, control, MIXER_MIDDLE);
        }
        miso_frame::press(&mut f, state);
        put_deck(&mut f, SLOT_DECK1, &state.jog, state.tempo);
        put_deck(&mut f, SLOT_DECK2, &state.jog2, state.tempo2);
        put_knob(&mut f, state.rotary);
        if state.pressed.iter().any(|&bit| pulls_latch(bit)) {
            f[LATCH_AT] = LATCH_PRESSED;
        }
        if let Some((x, y)) = state.touch {
            miso_frame::put_le(&mut f, TOUCH_AT, x);
            miso_frame::put_le(&mut f, TOUCH_AT + 2, y);
        }
        miso_frame::clear(&mut f, state);
        if !state.power {
            miso_frame::set_bit(&mut f, POWER_FLAG, false);
        }
        stamp_crcs(&mut f);
        f
    }
}

// ── Lamps ───────────────────────────────────────────────────────────────────

/// The right deck's lamps sit this many bytes after the left deck's in the
/// erp write.
pub const MOSI_DECK2_STRIDE: usize = 0x38;

/// Where the erp write keeps a lamp of the left deck.
#[derive(Copy, Clone, Debug)]
enum Wire {
    /// A 2-bit level at `(byte, shift)`: 0 off, 1 dim, 2 on.
    Level(usize, u32),
    /// The red, green and blue bytes from this offset.
    Rgb(usize),
}

const fn level(byte: usize, shift: u32) -> Wire {
    Wire::Level(at(SLOT_ERP, byte), shift)
}

const fn mixer_level(byte: usize, shift: u32) -> Wire {
    Wire::Level(at(SLOT_MIXER, byte), shift)
}

const fn rgb(byte: usize) -> Wire {
    Wire::Rgb(at(SLOT_ERP, byte))
}

/// The left deck's lamps. Level 1 is a key's dim state: JOG MODE while
/// VINYL is off, BEAT SYNC after use, MASTER on the deck that is not the
/// tempo master. Byte 0x08 bits 6-7 are lit dim at rest and not identified.
const DECK_LAMPS: &[(Lamp, Wire)] = &[
    (Lamp::Slip, level(0x08, 0)),
    (Lamp::MasterTempo, level(0x08, 2)),
    (Lamp::Master, level(0x08, 4)),
    (Lamp::Reloop, level(0x09, 0)),
    (Lamp::KeySync, level(0x09, 2)),
    (Lamp::TempoReset, level(0x09, 4)),
    (Lamp::BeatSync, level(0x09, 6)),
    (Lamp::LoopOut, level(0x0a, 4)),
    (Lamp::LoopIn, level(0x0a, 6)),
    (Lamp::Play, level(0x0b, 0)),
    (Lamp::Cue, level(0x0b, 2)),
    (Lamp::JogModeVinyl, level(0x0c, 4)),
    (Lamp::VinylSpeedAdjust, level(0x0c, 6)),
    (Lamp::PadHotCue, rgb(0x0e)),
    (Lamp::PadBeatLoop, rgb(0x12)),
    (Lamp::PadSlipLoop, rgb(0x16)),
    (Lamp::PadBeatJump, rgb(0x1a)),
    (Lamp::HotA, rgb(0x1e)),
    (Lamp::HotB, rgb(0x22)),
    (Lamp::HotC, rgb(0x26)),
    (Lamp::HotD, rgb(0x2a)),
    (Lamp::HotE, rgb(0x2e)),
    (Lamp::HotF, rgb(0x32)),
    (Lamp::HotG, rgb(0x36)),
    (Lamp::HotH, rgb(0x3a)),
];

/// Each deck's DECK SELECT lamps, left key first: the deck 3 and deck 1 keys
/// on the left deck, the deck 2 and deck 4 keys on the right deck.
const DECK_SELECT_LAMPS: [[Wire; 2]; 2] = [
    [level(0x0c, 2), level(0x0c, 0)],
    [
        level(0x0c + MOSI_DECK2_STRIDE, 0),
        level(0x0c + MOSI_DECK2_STRIDE, 2),
    ],
];

/// The lamps of the whole unit, the same for both decks.
const UNIT_LAMPS: &[(Lamp, Wire)] = &[
    (Lamp::Quantize, level(0x0a, 2)),
    (Lamp::Slot1, level(0x0b, 4)),
    (Lamp::Slot2, level(0x0b, 6)),
    (Lamp::Source, mixer_level(0x1a, 6)),
    (Lamp::Browse, mixer_level(0x1a, 4)),
    (Lamp::TagList, mixer_level(0x1a, 2)),
    (Lamp::Playlist, mixer_level(0x1a, 0)),
    (Lamp::Search, mixer_level(0x1b, 6)),
    (Lamp::Menu, mixer_level(0x1b, 4)),
    (Lamp::Rotary, mixer_level(0x1b, 0)),
    (Lamp::Load1, mixer_level(0x1c, 6)),
    (Lamp::Load2, mixer_level(0x1c, 4)),
    (Lamp::Load3, mixer_level(0x1c, 2)),
    (Lamp::Load4, mixer_level(0x1c, 0)),
];

/// What `f` says about the lamp at `wire`, `offset` bytes on.
fn read(f: &[u8], wire: Wire, offset: usize) -> LampState {
    match wire {
        Wire::Level(byte, shift) => {
            LampState::Step(StepLed::from_level((f[byte + offset] >> shift) & 0x03))
        }
        Wire::Rgb(base) => {
            let o = base + offset;
            LampState::Rgb(f[o], f[o + 1], f[o + 2])
        }
    }
}

/// The XDJ-AZ's MOSI decoder. The frame is the four buses in slot order, each
/// [`BUS_LEN`] bytes holding the bus's latest write.
#[derive(Debug)]
pub struct Mosi;

impl MosiCodec for Mosi {
    fn lamp(&self, frame: &[u8], lamp: Lamp) -> Option<LampState> {
        self.deck_lamp(frame, 0, lamp)
    }

    fn deck_lamp(&self, frame: &[u8], deck: usize, lamp: Lamp) -> Option<LampState> {
        if deck > 1 {
            return None;
        }
        let find = |table: &[(Lamp, Wire)]| table.iter().find(|(l, _)| *l == lamp).map(|&(_, w)| w);
        if let Some(wire) = find(UNIT_LAMPS) {
            return Some(read(frame, wire, 0));
        }
        let select = match lamp {
            Lamp::DeckSelectLeft => Some(0),
            Lamp::DeckSelectRight => Some(1),
            _ => None,
        };
        if let Some(side) = select {
            return Some(read(frame, DECK_SELECT_LAMPS[deck][side], 0));
        }
        let wire = find(DECK_LAMPS)?;
        Some(read(frame, wire, deck * MOSI_DECK2_STRIDE))
    }

    fn frame_len(&self) -> usize {
        FRAME_LEN
    }
}

/// The pads: the CDJ-3000's pad part, with the white the deck drives them in,
/// `b3 eb 5a`.
const PAD_LED: LedProfile = LedProfile {
    white: [0xb3, 0xeb, 0x5a],
    ..cdj3k::PAD_LED
};

/// The pad mode buttons, whose white the deck drives as `98 ff 9a`. The XDJ-AZ
/// has no other colour lamp, so every other part uses this profile.
const BUTTON_LED: LedProfile = LedProfile {
    dies: PRIMARY_DIES,
    gamma: 1.0,
    white: [0x98, 0xff, 0x9a],
    balance_whites_only: false,
};

pub const SPEC: ModelSpec = ModelSpec {
    title: "XDJ-AZ",
    slug: "xdjaz",
    aliases: &["az", "xdj-az", "147"],
    // The panel is 800x1280 in portrait. apl_start.sh rotates it with xrandr,
    // and the emulator scans it out in landscape.
    main_lcd: (1280, 800),
    touch: TouchSpace::ScreenPixels,
    model_env: "XDJAZ",
    emmc_index: 1,
    system_rev_env: Some("rev_system"),
    firmware_file_names: &["XDJAZ", "EP147"],
    decks: 2,
    miso: &Miso,
    mosi: &Mosi,
    leds: LedProfiles {
        pad: PAD_LED,
        slot: BUTTON_LED,
        ring: BUTTON_LED,
        on_air: BUTTON_LED,
        play_rim: BUTTON_LED,
        cue_rim: BUTTON_LED,
    },
    jog_brake: JogBrake::Adjustable,
    controls: Controls {
        beat_loop_encoder: false,
        direction_lever: false,
        vinyl_speed_knob: false,
    },
};
