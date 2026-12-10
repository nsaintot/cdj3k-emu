//! Every player's MISO encoding, through [`Model`].

use cdj3k_emu_panel::miso_frame::{JogState, PanelState, MISO_SIZE, ROTARY_IDLE};
use cdj3k_emu_panel::xdjaz::{self, at, BUS_LEN, CRC_AT, FRAME_LEN, SLOT_DECK1, SLOT_DECK2};
use cdj3k_emu_panel::{cdj3k, cdj3kx, crc16_x25, Btn, Direction, Model, TOUCH_DOWN};

#[test]
fn the_cdj3000x_idle_frame_is_the_cdj3000s_at_plus_4() {
    let f = cdj3kx::IDLE;
    assert_eq!(&f[0..4], &[0x01, 0x00, 0x00, 0x00]);
    assert_eq!(&f[6..9], &[0x01, 0x04, 0x03]);
    assert_eq!(f[16], 0x80);
    assert_eq!(&f[18..20], &ROTARY_IDLE.to_le_bytes());
    assert_eq!(&f[36..48], &cdj3k::IDLE[32..44]);
}

/// The states the golden frames below were taken in.
fn scenarios(model: Model) -> Vec<(&'static str, PanelState)> {
    let rest = PanelState::at_rest;
    let play = model.button(Btn::Play);
    let hot_c = model.button(Btn::HotC);
    vec![
        ("idle", rest()),
        (
            "buttons",
            PanelState {
                pressed: play.into_iter().chain(hot_c).chain([(3, 0x10)]).collect(),
                cleared: vec![(18, 0x40)],
                ..rest()
            },
        ),
        (
            "analog",
            PanelState {
                tempo: 0.73,
                jog: JogState {
                    pos: 0x1234,
                    vel: 0x0456,
                    touch: 0x0c,
                    revs: 3.25,
                    rps: 2.5,
                    touched: false,
                },
                rotary: 0x7ff1,
                beat_loop: 0x2345,
                direction: Direction::Reverse,
                vinyl: 200,
                touch: Some((0x8123, 0x0456)),
                ..rest()
            },
        ),
        (
            "tempo0",
            PanelState {
                tempo: 0.0,
                jog: JogState {
                    touch: 0x04,
                    ..rest().jog
                },
                ..rest()
            },
        ),
        (
            "tempo1",
            PanelState {
                tempo: 1.0,
                jog: JogState {
                    touch: 0x04,
                    ..rest().jog
                },
                direction: Direction::SlipReverse,
                vinyl: 7,
                ..rest()
            },
        ),
        (
            "poweroff",
            PanelState {
                pressed: play.into_iter().collect(),
                tempo: 0.25,
                jog: JogState {
                    pos: 9,
                    vel: 8,
                    touch: 0x03,
                    revs: -0.5,
                    rps: -1.0,
                    touched: true,
                },
                rotary: 3,
                vinyl: 1,
                touch: Some((5, 6)),
                power: false,
                ..rest()
            },
        ),
    ]
}

/// Whole frames for the [`scenarios`], each player's encoder end to end.
const GOLDEN: &[(&str, &str, &str)] = &[
    ("cdj3k", "idle", "0000010403000000000000008100ffff00000000007f507f00000000ffff00005101d5d6d6d5d5d6d6d5d5d6000000000000000000000000000000000000230b"),
    ("cdj3k", "buttons", "0000011403010000000400008100ffff00000000007f507f00000000ffff00005101d5d6d6d5d5d6d6d5d5d6000000000000000000000000000000000000107d"),
    ("cdj3k", "analog", "0000010401000000000000008100f17f23815604007f82bac800341256040c005101d5d6d6d5d5d6d6d5d5d6000000000000000000000000000000000000fe29"),
    ("cdj3k", "tempo0", "0000010403000000000000008100ffff00000000007f000000000000ffff04005101d5d6d6d5d5d6d6d5d5d60000000000000000000000000000000000002fa1"),
    ("cdj3k", "tempo1", "0000010402000000000000008100ffff00000000007fffff07000000ffff04005101d5d6d6d5d5d6d6d5d5d60000000000000000000000000000000000008f83"),
    ("cdj3k", "poweroff", "0000010403010000000000000100030005000600007fa83f01000900080003005101d5d6d6d5d5d6d6d5d5d6000000000000000000000000000000000000b5f7"),
    ("cdj3kx", "idle", "010000000000010403000000800000008000ffff00000000007f507f00000000ffff00005101d5d6d6d5d5d6d6d5d5d60000000000000000000000000000e88f"),
    ("cdj3kx", "buttons", "010000100000010403010000800400008000bfff00000000007f507f00000000ffff00005101d5d6d6d5d5d6d6d5d5d600000000000000000000000000005790"),
    ("cdj3kx", "analog", "010000000000010401000000800000008000f17f23815604007f82bac800341256040c005101d5d6d6d5d5d6d6d5d5d6000000000000000000000000000033b6"),
    ("cdj3kx", "tempo0", "010000000000010403000000800000008000ffff00000000007f000000000000ffff04005101d5d6d6d5d5d6d6d5d5d60000000000000000000000000000061a"),
    ("cdj3kx", "tempo1", "010000000000010402000000800000008000ffff00000000007fffff07000000ffff04005101d5d6d6d5d5d6d6d5d5d60000000000000000000000000000dc5a"),
    ("cdj3kx", "poweroff", "010000000000010403010000000000000000030005000600007fa83f01000900080003005101d5d6d6d5d5d6d6d5d5d60000000000000000000000000000f829"),
    ("cdj1500x", "idle", "010000001ff81ff8000000000000ffff00000000ffff000001d80000000080000000000000000000000000000000000000000000000000000000000000000000"),
    ("cdj1500x", "buttons", "010000101ff81ff8000000000000ffff40002000ffff00008fba0000000080000000000000000000000000000000000000000000000000000000000000000000"),
    ("cdj1500x", "analog", "010000002ead1ff8234500000924022c000000027ff100007b6e2381560480000000000000000000000000000000000000000000000000000000000000000000"),
    ("cdj1500x", "tempo0", "0100000000001ff8000000000000ffff00000000ffff0000646a0000000080000000000000000000000000000000000000000000000000000000000000000000"),
    ("cdj1500x", "tempo1", "010000003ff01ff8000000000000ffff00000000ffff000088bf0000000080000000000000000000000000000000000000000000000000000000000000000000"),
    ("cdj1500x", "poweroff", "010000000ffc1ff800000000fe98056d4000000100030000ca3a0500060000000000000000000000000000000000000000000000000000000000000000000000"),
    ("xdjaz", "idle", "0001000000000000000000000000000000000000000000000100000039480000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000008000000000000000000000000000000000000000020100000000530000000000ffff000005020602cd0000000000000000000000000000000000624b000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000301020101010800000080808080008000000000000010000000000000ff0000000080008080808000808080800080808080008080808000808080800080808080008080802a02ff008000c0807980000000000001000a00b004f4010058000058f8000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000020100000000440000006800ffff000005020502c20069000000000000000000000000000000a37800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ("xdjaz", "buttons", "00010010000000000000020000000400000000000000000001000000ef050000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000008000000000000000000000000000000000000000020100000000530000000000ffff000005020602cd0000000000000000000000000000000000624b000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000301020101010800000080808080008000000000000010000000000000ff0000000080008080808000808080800080808080008080808000808080800080808080008080802a02ff008000c0807980000000000001000a00b004f4010058000058f8000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000020100000000440000006800ffff000005020502c20069000000000000000000000000000000a37800000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ("xdjaz", "analog", "0001000000000000000000000000000000000000000000000100000039480000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000238156048000000000000000000000000000000000000000020100000000530000000000ffff000005020602cd0000000000000000000000000000000000624b000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000301020101010800000080808080008000000000000010000000000000ff0000000072008080808000808080800080808080008080808000808080800080808080008080802a02ff008000c0807980000000000001000a00b004f40100580000c16a0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000201000000004400000c8a297b000000ee020502c20069000000000000000000000000000000667c00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ("xdjaz", "tempo0", "0001000000000000000000000000000000000000000000000100000039480000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000008000000000000000000000000000000000000000020100000000530000000000ffff000005020602cd0000000000000000000000000000000000624b000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000301020101010800000080808080008000000000000010000000000000ff0000000080008080808000808080800080808080008080808000808080800080808080008080802a02ff008000c0807980000000000001000a00b004f4010058000058f8000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000020100000000440000006800ffff00000b000502c200690000000000000000000000000000003b9b00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ("xdjaz", "tempo1", "0001000000000000000000000000000000000000000000000100000039480000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000008000000000000000000000000000000000000000020100000000530000000000ffff000005020602cd0000000000000000000000000000000000624b000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000301020101010800000080808080008000000000000010000000000000ff0000000080008080808000808080800080808080008080808000808080800080808080008080802a02ff008000c0807980000000000001000a00b004f4010058000058f8000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000020100000000440000006800ffff0000ff030502c200690000000000000000000000000000002b2600000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
    ("xdjaz", "poweroff", "00010000000000000000020000000000000000000000000001000000e6b10000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000050006000000000000000000000000000000000000000000020100000000530000000000ffff000005020602cd0000000000000000000000000000000000624b000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000301020101010800000080808080008000000000000010000000000000ff0000000084008080808000808080800080808080008080808000808080800080808080008080802a02ff008000c0807980000000000001000a00b004f40100580000090e0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000201000000004400000b14fa3501000008010502c20069000000000000000000000000000000567400000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"),
];

#[test]
fn every_player_encodes_its_golden_frames() {
    for model in Model::ALL {
        for (name, state) in scenarios(model) {
            let (_, _, want) = GOLDEN
                .iter()
                .find(|(slug, n, _)| *slug == model.spec().slug && *n == name)
                .unwrap_or_else(|| panic!("no golden for {model} {name}"));
            let got: String = model
                .encode(&state)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(&got, want, "{model} {name}");
        }
    }
}

/// A button resolves in the player's own frame.
#[test]
fn buttons_resolve_in_the_players_own_frame() {
    let (byte, mask) = Btn::Play.bit().unwrap();
    assert_eq!(Model::Cdj3k.button(Btn::Play), Some((byte, mask)));
    assert_eq!(
        Model::Cdj3kx.button(Btn::Play),
        Some((byte + cdj3kx::MISO_SHIFT, mask))
    );
    // Case and the raw form are accepted the same way on either player.
    assert_eq!(
        Model::Cdj3kx.button_by_name("play"),
        Model::Cdj3kx.button(Btn::Play)
    );
    assert_eq!(Model::Cdj3kx.button_by_name("12:0x01"), Some((12, 0x01)));
    assert_eq!(Model::Cdj3k.button_by_name("64:0x01"), None);
    assert_eq!(Model::Cdj3k.button_by_name("NOT_A_BUTTON"), None);
}

/// The CDJ-3000X uses the CDJ-3000's SD cover state bit, at the shifted
/// offset, for USB 2 STOP, a button the CDJ-3000 does not have.
#[test]
fn a_player_can_add_a_button() {
    let (byte, mask) = Btn::Usb2Stop.bit().unwrap();
    assert_eq!(
        Model::Cdj3kx.button(Btn::Usb2Stop),
        Some((byte + cdj3kx::MISO_SHIFT, mask))
    );
    assert_eq!(Model::Cdj3k.button(Btn::Usb2Stop), None);
}

/// The guest forwarder powers the deck off when the flag it reads drops:
/// byte 12 on the RK3399 decks, where the CDJ-3000X also clears its own
/// shifted copy; byte 30 on the CDJ-1500X, whose byte 12 is panel data.
#[test]
fn power_off_reaches_every_bit_the_guest_reads() {
    let off = PanelState {
        power: false,
        ..PanelState::at_rest()
    };
    let on = PanelState::at_rest();

    let f = Model::Cdj3kx.encode(&off);
    assert_eq!(f[12] & 0x80, 0);
    assert_eq!(f[16] & 0x80, 0);
    let f = Model::Cdj3kx.encode(&on);
    assert_eq!(f[12] & 0x80, 0x80);
    assert_eq!(f[16] & 0x80, 0x80);

    assert_eq!(Model::Cdj3k.encode(&off)[12] & 0x80, 0);
    assert_eq!(Model::Cdj3k.encode(&on)[12] & 0x80, 0x80);

    assert_eq!(Model::Cdj1500x.encode(&on)[30] & 0x80, 0x80);
    let f = Model::Cdj1500x.encode(&off);
    assert_eq!(f[30] & 0x80, 0);
    assert_eq!(f[12], 0);
}

/// Every RK3399 player answers to every shared button.
#[test]
fn the_rk3399_players_resolve_every_shared_button() {
    for model in [Model::Cdj3k, Model::Cdj3kx] {
        for &btn in Btn::SHARED {
            let bit = model
                .button(btn)
                .unwrap_or_else(|| panic!("{model} has no {}", btn.name()));
            assert!(
                bit.0 < MISO_SIZE - 2,
                "{model} {} runs off the frame",
                btn.name()
            );
        }
    }
}

/// The CRC lands where each player's sub-CPU checks it.
#[test]
fn the_crc_lands_where_each_player_checks_it() {
    let rest = PanelState::at_rest();
    let f = Model::Cdj3k.encode(&rest);
    assert_eq!(&f[62..64], &crc16_x25(&f[..62]).to_le_bytes());
    let f = Model::Cdj1500x.encode(&rest);
    assert_eq!(&f[24..26], &crc16_x25(&f[..24]).to_be_bytes());
}

// ── XDJ-AZ ──────────────────────────────────────────────────────────────────

/// Every button of every list.
fn all_buttons() -> impl Iterator<Item = Btn> {
    Btn::SHARED
        .iter()
        .chain(Btn::EXTRA)
        .chain(Btn::OWN)
        .copied()
}

/// The XDJ-AZ's buttons that each deck has, with the left deck's erp bit.
const AZ_DECK_BUTTONS: &[(Btn, (usize, u8))] = &[
    (Btn::Play, (10, 0x02)),
    (Btn::Cue, (10, 0x04)),
    (Btn::LoopIn, (8, 0x40)),
    (Btn::LoopOut, (8, 0x20)),
    (Btn::Reloop, (9, 0x08)),
    (Btn::CallPrev, (12, 0x20)),
    (Btn::CallNext, (12, 0x10)),
    (Btn::Delete, (12, 0x40)),
    (Btn::Memory, (12, 0x80)),
    (Btn::BeatloopHalf, (12, 0x04)),
    (Btn::Beatloop2x, (12, 0x08)),
    (Btn::BeatjumpPrev, (9, 0x40)),
    (Btn::BeatjumpNext, (9, 0x20)),
    (Btn::Slip, (8, 0x04)),
    (Btn::SlipReverse, (8, 0x80)),
    (Btn::VinylSpeedAdjust, (12, 0x01)),
    (Btn::JogMode, (12, 0x02)),
    (Btn::BeatSync, (8, 0x02)),
    (Btn::KeySync, (9, 0x02)),
    (Btn::Master, (8, 0x10)),
    (Btn::TempoRange, (9, 0x10)),
    (Btn::TempoReset, (9, 0x04)),
    (Btn::MasterTempo, (8, 0x08)),
    (Btn::TrackPrev, (11, 0x08)),
    (Btn::TrackNext, (11, 0x04)),
    (Btn::SearchPrev, (11, 0x02)),
    (Btn::SearchNext, (11, 0x01)),
    (Btn::Shift, (9, 0x80)),
    (Btn::PadHotCue, (13, 0x01)),
    (Btn::PadBeatLoop, (13, 0x02)),
    (Btn::PadSlipLoop, (13, 0x04)),
    (Btn::PadBeatJump, (13, 0x08)),
    (Btn::HotA, (14, 0x01)),
    (Btn::HotB, (14, 0x02)),
    (Btn::HotC, (14, 0x04)),
    (Btn::HotD, (14, 0x08)),
    (Btn::HotE, (14, 0x10)),
    (Btn::HotF, (14, 0x20)),
    (Btn::HotG, (14, 0x40)),
    (Btn::HotH, (14, 0x80)),
];

/// The XDJ-AZ's buttons of the whole unit, as (slot, byte, mask).
const AZ_UNIT_BUTTONS: &[(Btn, (usize, usize, u8))] = &[
    (Btn::Quantize, (0, 10, 0x01)),
    (Btn::UsbStop, (0, 24, 0x02)),
    (Btn::Usb2Stop, (0, 24, 0x04)),
    (Btn::Source, (2, 32, 0x80)),
    (Btn::Browse, (2, 32, 0x40)),
    (Btn::TagList, (2, 32, 0x20)),
    (Btn::Playlist, (2, 32, 0x10)),
    (Btn::SearchMenu, (2, 32, 0x08)),
    (Btn::Menu, (2, 32, 0x04)),
    (Btn::Back, (2, 33, 0x80)),
    (Btn::TagTrack, (2, 33, 0x40)),
    (Btn::TrackFilter, (2, 33, 0x20)),
    (Btn::Shortcut, (2, 33, 0x10)),
    (Btn::Load1, (2, 33, 0x08)),
    (Btn::Load2, (2, 33, 0x04)),
    (Btn::Load3, (2, 33, 0x02)),
    (Btn::Load4, (2, 33, 0x01)),
    (Btn::RotaryPress, (2, 31, 0x01)),
    (Btn::MixerSettings, (2, 0x18, 0x10)),
];

/// The right deck's buttons sit 8 bytes after the left deck's; DECK SELECT
/// swaps its pair, and the unit's buttons are the same for both decks.
#[test]
fn the_xdjaz_maps_each_deck_and_the_unit() {
    let az = Model::XdjAz;
    for &(btn, (byte, mask)) in AZ_DECK_BUTTONS {
        assert_eq!(az.deck_button(0, btn), Some((byte, mask)), "{btn:?}");
        assert_eq!(az.deck_button(1, btn), Some((byte + 8, mask)), "{btn:?}");
        assert_eq!(az.button(btn), az.deck_button(0, btn));
    }
    for &(btn, (slot, byte, mask)) in AZ_UNIT_BUTTONS {
        let bit = Some((at(slot, byte), mask));
        assert_eq!(az.deck_button(0, btn), bit, "{btn:?}");
        assert_eq!(az.deck_button(1, btn), bit, "{btn:?}");
    }
    // Decks 3 and 1 on the left deck, decks 2 and 4 on the right deck.
    assert_eq!(az.deck_button(0, Btn::DeckSelectLeft), Some((9, 0x01)));
    assert_eq!(az.deck_button(0, Btn::DeckSelectRight), Some((8, 0x01)));
    assert_eq!(az.deck_button(1, Btn::DeckSelectLeft), Some((16, 0x01)));
    assert_eq!(az.deck_button(1, Btn::DeckSelectRight), Some((17, 0x01)));
    // Every other button is one the XDJ-AZ lacks, and there is no third deck.
    for btn in all_buttons() {
        let listed = AZ_DECK_BUTTONS.iter().any(|(b, _)| *b == btn)
            || AZ_UNIT_BUTTONS.iter().any(|(b, _)| *b == btn)
            || matches!(btn, Btn::DeckSelectLeft | Btn::DeckSelectRight);
        assert_eq!(az.button(btn).is_some(), listed, "{btn:?}");
        assert_eq!(az.deck_button(2, btn), None, "{btn:?}");
    }
}

/// Each button sits in its bus's payload before the CRC, and no two buttons
/// of a deck share a bit.
#[test]
fn every_xdjaz_button_is_covered_by_its_bus_crc() {
    for deck in 0..2 {
        let bits: Vec<(Btn, (usize, u8))> = all_buttons()
            .filter_map(|b| Some((b, Model::XdjAz.deck_button(deck, b)?)))
            .collect();
        for (i, &(btn, (byte, mask))) in bits.iter().enumerate() {
            assert!(byte < FRAME_LEN, "{btn:?} runs off the frame");
            let slot = byte / BUS_LEN;
            assert!(
                byte % BUS_LEN < CRC_AT[slot],
                "{btn:?} is not under its bus CRC"
            );
            assert_eq!(mask.count_ones(), 1, "{btn:?}");
            for &(other, bit) in &bits[i + 1..] {
                assert_ne!((byte, mask), bit, "{btn:?} and {other:?} share a bit");
            }
        }
    }
}

/// Each bus's CRC-16/X-25 covers the bytes before it, little-endian.
fn assert_bus_crcs(f: &[u8], what: &str) {
    assert_eq!(f.len(), FRAME_LEN, "{what}");
    for (slot, crc_at) in CRC_AT.into_iter().enumerate() {
        let bus = &f[at(slot, 0)..at(slot, BUS_LEN)];
        let want = crc16_x25(&bus[..crc_at]).to_le_bytes();
        assert_eq!(&bus[crc_at..crc_at + 2], &want, "{what} slot {slot}");
    }
}

#[test]
fn the_xdjaz_stamps_every_bus_crc() {
    for (name, state) in scenarios(Model::XdjAz) {
        assert_bus_crcs(&Model::XdjAz.encode(&state), name);
    }
    // The idle frames carry the CRCs the stamp writes. The mixer's stored CRC
    // is the one for a browse knob counter of 1.
    let mut idle = xdjaz::IDLE;
    idle[xdjaz::KNOB_AT] = 1;
    let mut stamped = idle;
    xdjaz::stamp_crcs(&mut stamped);
    assert_eq!(stamped, idle);
}

/// The touch words sit at bytes 128 and 130 of the erp slot, and the X word
/// carries the contact flag.
#[test]
fn the_xdjaz_touch_words_carry_the_contact_flag() {
    let (x, y) = Model::XdjAz.touch_units(0.5, 0.25);
    assert_eq!((x, y), (639 | TOUCH_DOWN, 199));
    let f = Model::XdjAz.encode(&PanelState {
        touch: Some((x, y)),
        ..PanelState::at_rest()
    });
    assert_eq!(xdjaz::TOUCH_AT, 128);
    assert_eq!(&f[128..132], &[0x7f, 0x82, 0xc7, 0x00]);
    let f = Model::XdjAz.encode(&PanelState::at_rest());
    assert_eq!(&f[128..132], &[0; 4]);
}

/// The power flag is byte 132 bit 7, past the erp CRC: powering off changes
/// that bit and nothing else.
#[test]
fn the_xdjaz_power_flag_is_its_own_bit() {
    let on = Model::XdjAz.encode(&PanelState::at_rest());
    let off = Model::XdjAz.encode(&PanelState {
        power: false,
        ..PanelState::at_rest()
    });
    assert_eq!(xdjaz::POWER_FLAG, (132, 0x80));
    assert_eq!(on[132], 0x80);
    assert_eq!(off[132], 0x00);
    let differ: Vec<usize> = (0..FRAME_LEN).filter(|&i| on[i] != off[i]).collect();
    assert_eq!(differ, vec![132]);
}

/// The browse knob's counter starts at 128 and moves one count a detent; the
/// latch's bit 3 is clear after an odd number of detents.
#[test]
fn the_xdjaz_browse_knob_counts_detents_from_128() {
    let at_rotary = |rotary: u16| {
        let f = Model::XdjAz.encode(&PanelState {
            rotary,
            ..PanelState::at_rest()
        });
        (f[xdjaz::KNOB_AT], f[xdjaz::LATCH_AT])
    };
    assert_eq!(xdjaz::KNOB_AT, at(2, 34));
    assert_eq!(xdjaz::LATCH_AT, at(2, 6));
    assert_eq!(at_rotary(ROTARY_IDLE), (128, 0x08));
    assert_eq!(at_rotary(ROTARY_IDLE.wrapping_add(1)), (129, 0x00));
    assert_eq!(at_rotary(ROTARY_IDLE.wrapping_add(2)), (130, 0x08));
    assert_eq!(at_rotary(ROTARY_IDLE.wrapping_sub(3)), (125, 0x00));
    assert_eq!(at_rotary(ROTARY_IDLE.wrapping_add(127)), (255, 0x00));
}

/// A panel button, the knob push or MIXER SETTINGS pulls the press latch to
/// 0x00; a deck button or an erp button of the unit leaves it at 0x08.
#[test]
fn a_panel_button_pulls_the_xdjaz_press_latch() {
    let az = Model::XdjAz;
    let with = |btn: Btn| {
        let bit = az.button(btn).unwrap();
        let f = az.encode(&PanelState {
            pressed: vec![bit],
            ..PanelState::at_rest()
        });
        assert_ne!(f[bit.0] & bit.1, 0, "{btn:?} is not set");
        f[xdjaz::LATCH_AT]
    };
    for btn in [
        Btn::Browse,
        Btn::Menu,
        Btn::Back,
        Btn::Load4,
        Btn::RotaryPress,
        Btn::MixerSettings,
    ] {
        assert_eq!(with(btn), 0x00, "{btn:?}");
    }
    for btn in [Btn::Play, Btn::HotA, Btn::Quantize, Btn::UsbStop] {
        assert_eq!(with(btn), 0x08, "{btn:?}");
    }
    // A raw bit of a panel button pulls it too.
    let f = az.encode(&PanelState {
        pressed: vec![az.button_by_name("337:0x01").unwrap()],
        ..PanelState::at_rest()
    });
    assert_eq!(f[xdjaz::LATCH_AT], 0x00);
}

/// The mixer starts with the channel faders, the crossfader, the master LEVEL
/// and the four TRIM knobs at the middle of their travel.
#[test]
fn the_xdjaz_mixer_starts_at_the_middle() {
    let f = Model::XdjAz.encode(&PanelState::at_rest());
    let mx = |byte: usize| f[at(2, byte)];
    let ten = |hi: usize, lo: usize, shift: u32| {
        u16::from(mx(hi)) << 2 | u16::from((mx(lo) >> shift) & 0x03)
    };
    for (hi, lo, shift) in [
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
    ] {
        assert_eq!(
            ten(hi, lo, shift),
            xdjaz::MIXER_MIDDLE,
            "control at {hi:#04x}"
        );
    }
    // The other controls keep their idle values, low bits included.
    assert_eq!(mx(0x25), xdjaz::MIXER_IDLE[0x25]);
    assert_eq!(mx(0x3c) & 0x3f, xdjaz::MIXER_IDLE[0x3c] & 0x3f);
}

/// The tempo fader spans 11 at the top, 517 at the centre detent and 1023
/// at the bottom; deck 1 is slot 3 and deck 2 slot 1.
#[test]
fn the_xdjaz_tempo_faders_span_their_travel() {
    let word = |f: &[u8], slot: usize| u16::from_le_bytes([f[at(slot, 16)], f[at(slot, 17)]]);
    for (travel, raw) in [(0.0, 11), (0.5, 517), (1.0, 1023)] {
        let f = Model::XdjAz.encode(&PanelState {
            tempo: travel,
            tempo2: 1.0 - travel,
            ..PanelState::at_rest()
        });
        assert_eq!(word(&f, SLOT_DECK1), raw, "deck 1 at {travel}");
        assert_eq!(word(&f, SLOT_DECK2), 1034 - raw, "deck 2 opposite {travel}");
    }
}

/// The jog's touch byte, position and period on each deck's bus.
#[test]
fn the_xdjaz_jogs_reach_their_own_bus() {
    let jog = |revs: f64, rps: f32, touched: bool| JogState {
        revs,
        rps,
        touched,
        ..PanelState::at_rest().jog
    };
    let fields = |f: &[u8], slot: usize| {
        let word = |o: usize| u16::from_le_bytes([f[at(slot, o)], f[at(slot, o + 1)]]);
        (f[at(slot, 9)], word(10), word(12))
    };
    // At rest, each bus keeps its idle position and reads stopped.
    let f = Model::XdjAz.encode(&PanelState::at_rest());
    assert_eq!(fields(&f, SLOT_DECK1), (0x00, 104, 0xffff));
    assert_eq!(fields(&f, SLOT_DECK2), (0x00, 0, 0xffff));
    // A hand turning deck 1 forward, and deck 2 backward, at 0.5 turns a
    // second, with deck 2 a quarter turn back from its start.
    let f = Model::XdjAz.encode(&PanelState {
        jog: jog(1.0, 0.5, true),
        jog2: jog(-0.25, -0.5, true),
        ..PanelState::at_rest()
    });
    assert_eq!(fields(&f, SLOT_DECK1), (0x0f, 104 + 3240, 617));
    assert_eq!(fields(&f, SLOT_DECK2), (0x0b, 0u16.wrapping_sub(810), 617));
    // A hand holding a still platter, and platters turning untouched.
    let f = Model::XdjAz.encode(&PanelState {
        jog: jog(0.0, 0.0, true),
        jog2: jog(0.0, 2.0, false),
        ..PanelState::at_rest()
    });
    assert_eq!(fields(&f, SLOT_DECK1), (0x0f, 104, 0xffff));
    assert_eq!(fields(&f, SLOT_DECK2).0, 0x0c);
    let f = Model::XdjAz.encode(&PanelState {
        jog2: jog(0.0, -2.0, false),
        ..PanelState::at_rest()
    });
    assert_eq!(fields(&f, SLOT_DECK2), (0x08, 0, 154));
    // The period never reads 0, which is an infinitely fast turn, and a
    // crawl reads as a still platter.
    let f = Model::XdjAz.encode(&PanelState {
        jog: jog(0.0, 1.0e9, false),
        jog2: jog(0.0, 1.0e-4, false),
        ..PanelState::at_rest()
    });
    assert_eq!(fields(&f, SLOT_DECK1).2, 1);
    assert_eq!(fields(&f, SLOT_DECK2), (0, 0, 0xffff));
}
