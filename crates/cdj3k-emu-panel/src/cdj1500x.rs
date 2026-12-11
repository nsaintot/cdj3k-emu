//! CDJ-1500X.
//!
//! The CDJ-1500X has a MISO frame of its own. The app reads 32 bytes from
//! `/dev/subucom_spi3.0`: a non-zero format version at byte 0, data up to byte
//! 23, and a big-endian CRC-16/X-25 over those bytes at 24. The app does not
//! check bytes 26-31: the touch words sit at 26 (see the guest shim's touch
//! path) and the emulator's power flag sits at 30 (see the guest forwarder's
//! power-off check).
//! Buttons are set while pressed. The two encoders (BROWSE at 20-21, BEAT
//! LOOP at 8-9) are absolute counters, big-endian; the deck differentiates
//! them and swallows the first frame, so where they start does not matter.
//! Byte 19 bit 2 flags the jog microcontroller as failed ("JOG uCom : NG" in
//! service mode) and stays clear; bits 0 and 1 are the jog's touch and its
//! direction of rotation.
//! The tempo fader is two 14-bit words, big-endian in the low 14 bits: the
//! wiper at 4-5 and the unit's centre-detent reading at 6-7. The deck places
//! the wiper on a 0-1023 scale, 511 at the detent, linear from 0 up to it and
//! from it up to [`TEMPO_TOP`]. The jog is a position counter at 12-13 and
//! the time between its encoder pulses, in microseconds, at 14-15. Both are
//! big-endian, and the period is `0xFFFF` when the jog is stopped. The deck
//! reads `1111.11 / word` as the jog's
//! speed in seconds of track a second, moves the track by it over time and
//! ignores the counter: the period has to follow the platter's actual motion,
//! slow drags included. One platter turn is [`JOG_SPEED_PER_TURN`] seconds of
//! track.
//!
//! Its MOSI frame is 32 bytes on the same node, and only bytes 0-13 carry
//! data. PLAY, CUE and the power lamp are bits; the hot cue pads and the EJECT
//! lamp are 2-bit levels (3 is full); the jog's ring meter is a value; the
//! light in the front casing's USB cavity is a colour. Two state bytes and a
//! big-endian CRC follow.
//! Byte 8 and the auto-standby request (byte 8 = 2, byte 10 = 0x53) are deck
//! state for the sub-CPU; byte 9 bits 0-2 are the sub-CPU test pattern
//! (service mode page 1) and bit 3 is always set.
//! Service mode's LED ALL ON page sends `c0 ff ff 63 ff ff ff 00 00 e8`.
//! BROWSE, BEAT LOOP and CALL/DELETE are not lit. The phone pad's bar is not
//! driven and is always lit white.
//!
//! Holding SHIFT and HOT CUE B enters service mode (see `pre-setting.sh`). Its
//! page 1
//! releases the page keys (BACK, TAG TRACK) once DELETE has been pressed and
//! released on it.

use crate::button::Btn;
use crate::cdj3kx;
use crate::frame::FrameBit;
use crate::lamp::Lamp;
use crate::miso_frame::{self, jog_period, MisoCodec, PanelState};
use crate::mosi_frame::{LampState, MosiCodec, StepLed};
use crate::spec::{Controls, JogBrake, ModelSpec, TouchSpace};

/// The emulator's power flag. When it is clear, the guest forwarder powers the
/// deck off.
pub const POWER_FLAG: FrameBit = (30, 0x80);

/// Where the two big-endian encoder counters sit: BROWSE (rotarySelector) and
/// BEAT LOOP.
const BROWSE_AT: usize = 20;
const BEAT_LOOP_AT: usize = 8;

/// Where the tempo wiper and the detent reading sit.
const TEMPO_AT: usize = 4;
const TEMPO_DETENT_AT: usize = 6;
/// The wiper at the end of travel.
pub const TEMPO_TOP: u16 = 0x3FF0;
/// The detent reading: half travel, so both halves of the fader span the same.
pub const TEMPO_DETENT: u16 = TEMPO_TOP / 2;

/// The jog's position counter and pulse period, and the touch and forward
/// bits beside the jog microcontroller's failure flag (19 b2, kept clear).
const JOG_POS_AT: usize = 12;
const JOG_PERIOD_AT: usize = 14;
const JOG_TOUCH: FrameBit = (19, 0x01);
const JOG_FORWARD: FrameBit = (19, 0x02);
/// The deck's jog speed, in seconds of track per second, when the platter
/// turns once a second. At this value a platter turn on screen follows the hub
/// ring, which the deck turns once per 1.8 s of track.
pub const JOG_SPEED_PER_TURN: f64 = 0.8;
/// Encoder pulses per turn. The deck reads `1111.11 / period_us` as its speed,
/// so one unit of speed is 900 pulses a second.
pub const JOG_PULSES_PER_REV: f64 = 900.0 * JOG_SPEED_PER_TURN;
/// The time, in seconds, the platter takes to stop from one turn a second.
/// Service mode's jog load check expects the speed to fall from 3 to 1.5
/// within 100-150 ms; this brake takes 125 ms.
const JOG_STOP_SECS: f32 = 0.125 * JOG_SPEED_PER_TURN as f32 / 1.5;

/// Writes a 14-bit tempo word at `at`, high byte first.
fn put_tempo_word(f: &mut [u8], at: usize, v: u16) {
    miso_frame::put_be(f, at, v & 0x3FFF);
}

/// The idle frame payload: the format version and the power flag are set, and
/// no button is pressed.
pub const IDLE: [u8; 62] = {
    let mut f = [0u8; 62];
    f[0] = 0x01;
    f[POWER_FLAG.0] = POWER_FLAG.1;
    f
};

/// Every button, by bit, from the EP166 `RxFormatField` dispatcher. Pads A-H
/// run down byte 18 from b7; the two encoder pushes are RELOOP (BEAT LOOP) and
/// ROTARY_PRESS (BROWSE). DELETE is the app's CALL/DELETE control. EJECT is
/// [`Btn::UsbStop`]; the physical power button at 23 b0 is not drawn.
const BUTTONS: &[(Btn, FrameBit)] = &[
    (Btn::Reloop, (10, 0x80)),
    (Btn::Delete, (16, 0x08)),
    (Btn::Play, (16, 0x40)),
    (Btn::Cue, (16, 0x80)),
    (Btn::Shift, (17, 0x01)),
    (Btn::HotA, (18, 0x80)),
    (Btn::HotB, (18, 0x40)),
    (Btn::HotC, (18, 0x20)),
    (Btn::HotD, (18, 0x10)),
    (Btn::HotE, (18, 0x08)),
    (Btn::HotF, (18, 0x04)),
    (Btn::HotG, (18, 0x02)),
    (Btn::HotH, (18, 0x01)),
    (Btn::Back, (22, 0x01)),
    (Btn::TagTrack, (22, 0x02)),
    (Btn::RotaryPress, (22, 0x80)),
    (Btn::UsbStop, (23, 0x02)),
];

/// The offset of the frame's big-endian CRC, which covers every byte before it.
const CRC_AT: usize = 24;

/// Where the shim reads the touch words: X, then Y, each a little-endian u16.
const TOUCH_AT: usize = 26;

/// The CDJ-1500X's MISO encoder. It starts from [`IDLE`], sets the pressed
/// bits, writes the encoders, the tempo, the jog and the touch words, clears
/// the released bits,
/// clears [`POWER_FLAG`] when the power is off and writes the CRC.
#[derive(Debug)]
pub struct Miso;

impl MisoCodec for Miso {
    fn button(&self, btn: Btn) -> Option<FrameBit> {
        BUTTONS.iter().find(|(b, _)| *b == btn).map(|(_, bit)| *bit)
    }

    fn encode(&self, state: &PanelState) -> Vec<u8> {
        let mut f = miso_frame::from_idle(&IDLE);
        miso_frame::press(&mut f, state);
        miso_frame::put_be(&mut f, BROWSE_AT, state.rotary);
        miso_frame::put_be(&mut f, BEAT_LOOP_AT, state.beat_loop);
        let wiper = (state.tempo.clamp(0.0, 1.0) * TEMPO_TOP as f32).round() as u16;
        put_tempo_word(&mut f, TEMPO_AT, wiper);
        put_tempo_word(&mut f, TEMPO_DETENT_AT, TEMPO_DETENT);
        let jog = &state.jog;
        let pulses = (jog.revs * JOG_PULSES_PER_REV).floor().rem_euclid(65536.0) as u16;
        miso_frame::put_be(&mut f, JOG_POS_AT, pulses);
        miso_frame::put_be(
            &mut f,
            JOG_PERIOD_AT,
            jog_period(jog.rps, JOG_PULSES_PER_REV),
        );
        miso_frame::set_bit(&mut f, JOG_TOUCH, jog.touched);
        miso_frame::set_bit(&mut f, JOG_FORWARD, jog.rps > 0.0);
        if let Some((x, y)) = state.touch {
            miso_frame::put_le(&mut f, TOUCH_AT, x);
            miso_frame::put_le(&mut f, TOUCH_AT + 2, y);
        }
        miso_frame::clear(&mut f, state);
        if !state.power {
            miso_frame::set_bit(&mut f, POWER_FLAG, false);
        }
        miso_frame::stamp_crc(&mut f, CRC_AT, true);
        f.to_vec()
    }
}

/// Lamp bits. `LED_STANDBY` is the power lamp left of DELETE.
const LED_PLAY: FrameBit = (0, 0x40);
const LED_CUE: FrameBit = (0, 0x80);
const LED_STANDBY: FrameBit = (9, 0x20);

/// Where the hot cue pads' 2-bit steps start: A-D in byte 1, E-H in byte 2,
/// the high pair first.
const PADS_AT: usize = 1;
/// The EJECT key's lamp, byte 9 bits 6-7.
const EJECT_STEP: (usize, u32) = (9, 6);
/// The jog's ring meter: 0 off to 0x63.
const JOG_METER_AT: usize = 3;
/// The jog hub's LED ring as byte 3 drives it: 72 bars lit two at a time, so
/// 36 positions.
pub const JOG_RING_POSITIONS: u8 = 36;
/// Byte 3 for the first position; the next 35 follow it.
const JOG_RING_FIRST: u8 = 0x29;
/// Byte 3 with every bar lit (service mode's LED ALL ON).
const JOG_RING_ALL: u8 = 0x63;

/// What the jog hub's LED ring shows.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum JogRing {
    Off,
    /// Every bar.
    All,
    /// The pair of bars at this position, 0 at the top and clockwise.
    At(u8),
}

/// The ring for a byte-3 meter value. A value that is neither a position nor
/// [`JogRing::All`] reads as off.
pub fn jog_ring(meter: u8) -> JogRing {
    match meter {
        JOG_RING_ALL => JogRing::All,
        v if (JOG_RING_FIRST..JOG_RING_FIRST + JOG_RING_POSITIONS).contains(&v) => {
            JogRing::At(v - JOG_RING_FIRST)
        }
        _ => JogRing::Off,
    }
}

/// The front casing's light in the USB cavity, R G B.
const SLOT_AT: usize = 4;

/// Where the CDJ-1500X keeps a lamp.
#[derive(Copy, Clone)]
enum Wire {
    Bit(FrameBit),
    /// A 2-bit level at `(byte, shift)`: 0 is off, 3 is full, and 1 or 2 is dim.
    Step((usize, u32)),
    /// A hot cue pad by index, with A at 0, counted from [`PADS_AT`].
    Pad(usize),
    Rgb(usize),
    Level(usize),
    Absent,
}

/// Each lamp's wire, in [`Lamp::ALL`] order: `WIRING[lamp as usize]`.
const WIRING: [(Lamp, Wire); Lamp::ALL.len()] = [
    (Lamp::KeySync, Wire::Absent),
    (Lamp::BeatSync, Wire::Absent),
    (Lamp::Master, Wire::Absent),
    (Lamp::Slip, Wire::Absent),
    (Lamp::Quantize, Wire::Absent),
    (Lamp::JogRing, Wire::Absent),
    (Lamp::JogRed, Wire::Absent),
    (Lamp::JogMeter, Wire::Level(JOG_METER_AT)),
    (Lamp::Source, Wire::Absent),
    (Lamp::Browse, Wire::Absent),
    (Lamp::TagList, Wire::Absent),
    (Lamp::Playlist, Wire::Absent),
    (Lamp::Search, Wire::Absent),
    (Lamp::Menu, Wire::Absent),
    (Lamp::Play, Wire::Bit(LED_PLAY)),
    (Lamp::Cue, Wire::Bit(LED_CUE)),
    (Lamp::LoopIn, Wire::Absent),
    (Lamp::LoopOut, Wire::Absent),
    (Lamp::Reloop, Wire::Absent),
    (Lamp::BeatJump4, Wire::Absent),
    (Lamp::BeatJump8, Wire::Absent),
    (Lamp::BeatJumpNext, Wire::Absent),
    (Lamp::BeatJumpPrev, Wire::Absent),
    (Lamp::TempoReset, Wire::Absent),
    (Lamp::MasterTempo, Wire::Absent),
    (Lamp::JogModeCdj, Wire::Absent),
    (Lamp::JogModeVinyl, Wire::Absent),
    (Lamp::Encoder, Wire::Absent),
    (Lamp::TrackSearch, Wire::Absent),
    (Lamp::Rev, Wire::Absent),
    (Lamp::HotA, Wire::Pad(0)),
    (Lamp::HotB, Wire::Pad(1)),
    (Lamp::HotC, Wire::Pad(2)),
    (Lamp::HotD, Wire::Pad(3)),
    (Lamp::HotE, Wire::Pad(4)),
    (Lamp::HotF, Wire::Pad(5)),
    (Lamp::HotG, Wire::Pad(6)),
    (Lamp::HotH, Wire::Pad(7)),
    (Lamp::Slot1, Wire::Rgb(SLOT_AT)),
    (Lamp::Slot2, Wire::Absent),
    (Lamp::OnAir, Wire::Absent),
    (Lamp::Rotary, Wire::Absent),
    (Lamp::Standby, Wire::Bit(LED_STANDBY)),
    (Lamp::Eject, Wire::Step(EJECT_STEP)),
    (Lamp::PadHotCue, Wire::Absent),
    (Lamp::PadBeatLoop, Wire::Absent),
    (Lamp::PadSlipLoop, Wire::Absent),
    (Lamp::PadBeatJump, Wire::Absent),
    (Lamp::VinylSpeedAdjust, Wire::Absent),
    (Lamp::DeckSelectLeft, Wire::Absent),
    (Lamp::DeckSelectRight, Wire::Absent),
    (Lamp::Load1, Wire::Absent),
    (Lamp::Load2, Wire::Absent),
    (Lamp::Load3, Wire::Absent),
    (Lamp::Load4, Wire::Absent),
];

/// The CDJ-1500X's MOSI decoder.
#[derive(Debug)]
pub struct Mosi;

impl MosiCodec for Mosi {
    fn lamp(&self, f: &[u8], lamp: Lamp) -> Option<LampState> {
        let step = |(byte, shift): (usize, u32)| {
            Some(LampState::Step(match (f[byte] >> shift) & 0x03 {
                0 => StepLed::Off,
                3 => StepLed::Full,
                _ => StepLed::Medium,
            }))
        };
        match WIRING[lamp as usize].1 {
            Wire::Bit((byte, mask)) => Some(LampState::Bit(f[byte] & mask != 0)),
            Wire::Step(at) => step(at),
            Wire::Pad(i) => step((PADS_AT + i / 4, 6 - 2 * (i % 4) as u32)),
            Wire::Rgb(at) => Some(LampState::Rgb(f[at], f[at + 1], f[at + 2])),
            Wire::Level(at) => Some(LampState::Level(f[at])),
            Wire::Absent => None,
        }
    }
}

pub const SPEC: ModelSpec = ModelSpec {
    title: "CDJ-1500X",
    slug: "cdj1500x",
    aliases: &["1500x", "1k5x"],
    // The CDJ-1500X uses the CDJ-3000X's 10.1-inch panel.
    main_lcd: (1280, 800),
    touch: TouchSpace::ScreenPixels,
    // The product UUID.
    model_env: "6516d11b-fad9-4f28-9a01-fd2af5e1ef40",
    emmc_index: 0,
    // The CDJ-1500X's environment has no `rev_*` variable.
    system_rev_env: None,
    // `CDJ1500Xv110.UPD`; the updater also takes `EP166v….UPD`.
    firmware_file_names: &["CDJ1500X", "EP166"],
    decks: 1,
    miso: &Miso,
    mosi: &Mosi,
    leds: cdj3kx::SPEC.leds,
    // The CDJ-1500X has no JOG ADJUST knob, so it uses a fixed brake that
    // passes service mode's jog load check.
    jog_brake: JogBrake::Fixed {
        stop_secs: JOG_STOP_SECS,
    },
    controls: Controls {
        beat_loop_encoder: true,
        direction_lever: false,
        vinyl_speed_knob: false,
    },
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::miso_frame::JogState;
    use crate::mosi_frame::MOSI_SIZE;
    use crate::Model;

    /// `WIRING[lamp as usize]` is that lamp's wire.
    #[test]
    fn wiring_follows_lamp_order() {
        for (i, (lamp, _)) in WIRING.iter().enumerate() {
            assert_eq!(*lamp, Lamp::ALL[i]);
            assert_eq!(*lamp as usize, i, "{lamp:?}");
        }
    }

    /// Each button is listed once, at a bit of its own, before the CRC, and
    /// resolves through the model.
    #[test]
    fn each_button_has_its_own_bit_before_the_crc() {
        for (i, (a, bit)) in BUTTONS.iter().enumerate() {
            assert_eq!(Model::Cdj1500x.button(*a), Some(*bit));
            assert!(bit.0 < CRC_AT, "{} is past the CRC", a.name());
            for (b, other) in &BUTTONS[i + 1..] {
                assert_ne!(a, b, "{} is listed twice", a.name());
                assert_ne!(bit, other, "{} and {} share a bit", a.name(), b.name());
            }
        }
    }

    /// The period word follows the speed service mode's load check reads,
    /// `1111.11 / word`, at [`JOG_SPEED_PER_TURN`] a turn a second, and a
    /// stopped jog sends `0xFFFF`.
    #[test]
    fn the_jog_period_is_the_pulse_time_at_the_platters_speed() {
        let rps = (11.111 / JOG_SPEED_PER_TURN) as f32;
        let period = |rps| jog_period(rps, JOG_PULSES_PER_REV);
        assert_eq!(period(0.0), miso_frame::JOG_PERIOD_STOPPED);
        assert_eq!(period(rps), 100);
        assert_eq!(period(-rps), 100);
        assert_eq!(period(0.001), miso_frame::JOG_PERIOD_STOPPED);
        let at = |revs: f64, rps: f32, touched: bool| {
            Model::Cdj1500x.encode(&PanelState {
                jog: JogState {
                    revs,
                    rps,
                    touched,
                    ..PanelState::at_rest().jog
                },
                ..PanelState::at_rest()
            })
        };
        let f = at(2.0, 1.0, true);
        assert_eq!(
            u16::from_be_bytes([f[12], f[13]]),
            (2.0 * JOG_PULSES_PER_REV) as u16
        );
        assert_eq!(f[19], 0x03);
        // Backward from the start wraps the counter; the jog uCom flag stays
        // clear.
        let f = at(-1.0 / JOG_PULSES_PER_REV, -1.0, false);
        assert_eq!(u16::from_be_bytes([f[12], f[13]]), 0xFFFF);
        assert_eq!(f[19], 0x00);
    }

    /// The window service mode's jog load check passes for the time the jog's
    /// speed takes to fall from 3 to 1.5.
    const JOG_LOAD_CHECK_MS: std::ops::RangeInclusive<f32> = 100.0..=150.0;

    /// The fixed brake passes the factory jog load check: the deck's speed
    /// falling from 3 to 1.5 is the platter slowing by
    /// `1.5 / JOG_SPEED_PER_TURN` turns a second, which under linear
    /// deceleration takes that many `stop_secs`.
    #[test]
    fn the_fixed_brake_passes_the_jog_load_check() {
        let JogBrake::Fixed { stop_secs } = SPEC.jog_brake else {
            panic!("the CDJ-1500X has no JOG ADJUST knob");
        };
        let ms = 1.5 / JOG_SPEED_PER_TURN as f32 * stop_secs * 1000.0;
        assert!(JOG_LOAD_CHECK_MS.contains(&ms), "{ms} ms");
    }

    /// The fader's ends and its detent land where service mode reads 0, 1023
    /// and 511: the wiper at 0, [`TEMPO_TOP`] and the detent reading.
    #[test]
    fn the_tempo_wiper_spans_the_travel_around_the_detent() {
        let word = |f: &[u8], at: usize| u16::from_be_bytes([f[at], f[at + 1]]);
        for (travel, wiper) in [(0.0, 0), (0.5, TEMPO_DETENT), (1.0, TEMPO_TOP)] {
            let f = Model::Cdj1500x.encode(&PanelState {
                tempo: travel,
                ..PanelState::at_rest()
            });
            assert_eq!(word(&f, TEMPO_AT), wiper, "travel {travel}");
            assert_eq!(word(&f, TEMPO_DETENT_AT), TEMPO_DETENT);
        }
    }

    /// Playback walks byte 3 from 0x29 to 0x4C, one position per value.
    #[test]
    fn the_jog_ring_has_thirty_six_positions() {
        assert_eq!(jog_ring(0), JogRing::Off);
        assert_eq!(jog_ring(0x29), JogRing::At(0));
        assert_eq!(jog_ring(0x4c), JogRing::At(JOG_RING_POSITIONS - 1));
        assert_eq!(jog_ring(0x4d), JogRing::Off);
        assert_eq!(jog_ring(0x63), JogRing::All);
    }

    /// Each pad reads its own 2-bit level, the high pair first.
    #[test]
    fn each_pad_reads_its_own_level() {
        for (i, pad) in Lamp::HOT_CUES.into_iter().enumerate() {
            for (level, want) in [
                (1, StepLed::Medium),
                (2, StepLed::Medium),
                (3, StepLed::Full),
            ] {
                let mut raw = [0u8; MOSI_SIZE];
                raw[PADS_AT + i / 4] = level << (6 - 2 * (i % 4));
                let f = Model::Cdj1500x.mosi_frame(raw);
                assert_eq!(f.step(pad), want, "{pad:?}");
                for &other in Lamp::ALL.iter().filter(|&&l| l != pad) {
                    assert!(!f.lit(other), "{pad:?} lights {other:?}");
                }
            }
        }
    }

    /// LED ALL ON, as service mode sends it, lights every lamp at full.
    #[test]
    fn led_all_on_lights_every_lamp() {
        let mut raw = [0u8; MOSI_SIZE];
        raw[..14].copy_from_slice(&[
            0xc0, 0xff, 0xff, 0x63, 0xff, 0xff, 0xff, 0x00, 0x00, 0xe8, 0x00, 0x00, 0xe0, 0xcd,
        ]);
        let f = Model::Cdj1500x.mosi_frame(raw);
        for pad in Lamp::HOT_CUES {
            assert_eq!(f.step(pad), StepLed::Full, "{pad:?}");
        }
        assert_eq!(f.step(Lamp::Eject), StepLed::Full);
        assert!(f.lit(Lamp::Cue));
        assert!(f.lit(Lamp::Play));
        assert!(f.lit(Lamp::Standby));
        assert_eq!(f.lamp(Lamp::JogMeter), Some(LampState::Level(0x63)));
        assert_eq!(f.rgb(Lamp::Slot1), Some((0xff, 0xff, 0xff)));
    }

    /// Each control's lamp goes out with the control in the operator check:
    /// the frames are the ones read after PLAY, CUE, EJECT and DELETE.
    #[test]
    fn the_operator_check_clears_each_lamp_with_its_control() {
        let frame = |head: [u8; 10]| {
            let mut raw = [0u8; MOSI_SIZE];
            raw[..10].copy_from_slice(&head);
            Model::Cdj1500x.mosi_frame(raw)
        };
        let all = frame([0xc0, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0xeb]);
        for lamp in [Lamp::Play, Lamp::Cue, Lamp::Eject, Lamp::Standby] {
            assert!(all.lit(lamp), "{lamp:?}");
        }
        let no_play = frame([0x80, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0xeb]);
        assert!(!no_play.lit(Lamp::Play) && no_play.lit(Lamp::Cue));
        let no_cue = frame([0x00, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0xeb]);
        assert!(!no_cue.lit(Lamp::Cue) && no_cue.lit(Lamp::Eject));
        let no_usb = frame([0x00, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0x2b]);
        assert!(!no_usb.lit(Lamp::Eject) && no_usb.lit(Lamp::Standby));
        let none = frame([0x00, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0x0b]);
        assert!(!none.lit(Lamp::Standby));
    }

    /// The meter and the cavity light's colour land where the TX builders
    /// write them.
    #[test]
    fn the_other_lamps_land_where_ep166_writes_them() {
        let mut raw = [0u8; MOSI_SIZE];
        raw[3] = 0x31;
        raw[4..7].copy_from_slice(&[0x10, 0x20, 0x30]);
        let f = Model::Cdj1500x.mosi_frame(raw);
        assert_eq!(f.lamp(Lamp::JogMeter), Some(LampState::Level(0x31)));
        assert_eq!(f.rgb(Lamp::Slot1), Some((0x10, 0x20, 0x30)));
        for pad in Lamp::HOT_CUES {
            assert!(!f.lit(pad), "{pad:?}");
        }
        // The state bytes and the CRC light no lamp.
        let mut raw = [0u8; MOSI_SIZE];
        raw[10..14].copy_from_slice(&[0x53, 0x55, 0xff, 0xff]);
        let f = Model::Cdj1500x.mosi_frame(raw);
        for &lamp in Lamp::ALL {
            assert!(!f.lit(lamp), "{lamp:?}");
        }
    }
}
