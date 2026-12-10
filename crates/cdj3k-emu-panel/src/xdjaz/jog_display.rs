//! The XDJ-AZ's jog displays: what the deck program sends them, and the
//! elapsed time in its status records.
//!
//! Both ride in the deck bus writes (slot 3 for the left side, slot 1 for the
//! right side). Each side's display shows one of two decks: deck 1 or 3 on the
//! left, deck 2 or 4 on the right. A write carries at most one display
//! message, and the bus alternates two status records, one per deck of that
//! side.
//!
//! | Offset | Field |
//! |---|---|
//! | `0x08` | Status record id: `0x31` deck 1 and `0x11` deck 3 on the left, `0x41` deck 2 and `0x21` deck 4 on the right |
//! | `0x24` | Elapsed time: minutes, seconds, then milliseconds as u16 LE; `ff bf ff ff` while the side shows its other deck, zeros while the deck has no track |
//! | `0x4c` | 1 when the write carries a display message |
//! | `0x4e` | Message sequence number, u16 LE; a repeated write repeats it |
//! | `0x50` | The deck the message is for, times `0x10`: `0x30` for deck 3 |
//! | `0x51` | Message id |
//! | `0x52`, `0x54` | Piece number (from 1) and piece count, u16 LE |
//! | `0x56` | 58 bytes of the piece |
//!
//! | Id | Message |
//! |---|---|
//! | `0x2d` | A track is loading or unloading: the track's length in ms, 24-bit LE at byte 2 of the piece; 0 in the first copies of a load and when the deck unloads |
//! | `0x2c` | The overview waveform: one header byte, then 7 bytes a column. Sent again as the deck analyses the track; a column not analysed yet has zero height |
//! | `0x33` | The artwork: its length, 24-bit LE, then a JPEG |

use super::{at, BUS_LEN, SLOT_DECK1, SLOT_DECK2};

/// The decks each side's display can show: deck 1 or 3 on the left, deck 2
/// or 4 on the right. Messages and status records name a deck by its index
/// in its side's pair.
pub const SIDE_DECKS: [[u8; 2]; 2] = [[1, 3], [2, 4]];

const RECORD_ID: usize = 0x08;
const RECORD_ELAPSED: usize = 0x24;
/// The minutes byte while the side shows its other deck.
const HIDDEN: u8 = 0xff;
/// The status record ids of each side's two decks, in [`SIDE_DECKS`] order.
const RECORD_IDS: [[u8; 2]; 2] = [[0x31, 0x11], [0x41, 0x21]];

const MSG_PRESENT: usize = 0x4c;
const MSG_SEQ: usize = 0x4e;
const MSG_DISPLAY: usize = 0x50;
const MSG_ID: usize = 0x51;
const MSG_INDEX: usize = 0x52;
const MSG_TOTAL: usize = 0x54;
const MSG_DATA: usize = 0x56;
const MSG_DATA_LEN: usize = 58;

const ID_OVERVIEW: u8 = 0x2c;
const ID_LOAD: u8 = 0x2d;
const ID_ART: u8 = 0x33;

/// Bytes of one overview column: RGB565 LE, two zero bytes, the column's
/// height, the height of its brighter lower part, a zero byte.
const COLUMN_LEN: usize = 7;

/// Side `side`'s deck bus write in a whole MOSI frame: 0 is the left side,
/// 1 the right side. `None` when the frame is too short to hold it.
pub fn deck_bus(frame: &[u8], side: usize) -> Option<&[u8]> {
    let slot = [SLOT_DECK1, SLOT_DECK2][side];
    frame.get(at(slot, 0)..at(slot, BUS_LEN))
}

/// What a deck's status record says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckStatus {
    /// The side's display shows the side's other deck.
    Hidden,
    /// The display shows this deck, and the record holds no time: the deck
    /// has no track, or the record is being rewritten.
    Blank,
    /// The display shows this deck, which has played this many ms of its
    /// track.
    Elapsed(u32),
}

/// The status in side `side`'s deck bus write, when the write is one of its
/// decks' status records, with that deck's index in [`SIDE_DECKS`].
pub fn status(bus: &[u8], side: usize) -> Option<(usize, DeckStatus)> {
    let id = bus.get(RECORD_ID)?;
    let deck = RECORD_IDS[side].iter().position(|r| r == id)?;
    let t = bus.get(RECORD_ELAPSED..RECORD_ELAPSED + 4)?;
    let status = if t[0] == HIDDEN {
        DeckStatus::Hidden
    } else if t == [0; 4] {
        DeckStatus::Blank
    } else {
        let ms = u32::from(u16::from_le_bytes([t[2], t[3]]));
        DeckStatus::Elapsed((u32::from(t[0]) * 60 + u32::from(t[1])) * 1000 + ms)
    };
    Some((deck, status))
}

/// One column of a track's overview waveform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveColumn {
    pub rgb: [u8; 3],
    /// The column's height, up to about 40.
    pub height: u8,
    /// The height of the column's brighter lower part.
    pub inner: u8,
}

/// A whole message for a jog display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JogEvent {
    /// A track is loading or unloading, so the display's content is gone.
    /// The length is 0 in the first copies of a load and for an unload, and
    /// the track's length in ms in the last copies of a load.
    Load { length_ms: u32 },
    /// The new track's overview waveform.
    Overview(Vec<WaveColumn>),
    /// The new track's artwork, a JPEG.
    Art(Vec<u8>),
}

/// A message sent in pieces numbered from 1. A piece out of order drops that
/// copy of the message.
#[derive(Debug, Default)]
struct Pieces {
    data: Vec<u8>,
    next: u16,
}

impl Pieces {
    fn add(&mut self, index: u16, total: u16, piece: &[u8]) -> Option<Vec<u8>> {
        if index == 1 {
            self.data.clear();
            self.next = 1;
        }
        if index == 0 || index != self.next {
            self.next = 0;
            return None;
        }
        self.data.extend_from_slice(piece);
        if index == total {
            self.next = 0;
            return Some(std::mem::take(&mut self.data));
        }
        self.next += 1;
        None
    }
}

/// Follows one side's jog display messages.
#[derive(Debug)]
pub struct JogDisplayFeed {
    side: usize,
    seq: Option<u16>,
    /// Each deck's messages, in [`SIDE_DECKS`] order.
    art: [Pieces; 2],
    overview: [Pieces; 2],
}

impl JogDisplayFeed {
    /// A feed for side `side`: 0 is the left side, 1 the right side.
    pub fn new(side: usize) -> Self {
        Self {
            side,
            seq: None,
            art: Default::default(),
            overview: Default::default(),
        }
    }

    /// Take one deck bus write of this side. Returns a message once its last
    /// piece is in, with its deck's index in [`SIDE_DECKS`].
    pub fn feed(&mut self, bus: &[u8]) -> Option<(usize, JogEvent)> {
        if bus.len() < MSG_DATA + MSG_DATA_LEN || bus[MSG_PRESENT] != 1 {
            return None;
        }
        let deck = SIDE_DECKS[self.side]
            .iter()
            .position(|&d| bus[MSG_DISPLAY] == d << 4)?;
        let le = |o: usize| u16::from_le_bytes([bus[o], bus[o + 1]]);
        let seq = le(MSG_SEQ);
        if self.seq.replace(seq) == Some(seq) {
            return None;
        }
        let piece = &bus[MSG_DATA..MSG_DATA + MSG_DATA_LEN];
        let (index, total) = (le(MSG_INDEX), le(MSG_TOTAL));
        let event = match bus[MSG_ID] {
            ID_LOAD => Some(JogEvent::Load {
                length_ms: u24(&piece[2..5]),
            }),
            ID_OVERVIEW => self.overview[deck]
                .add(index, total, piece)
                .map(|data| JogEvent::Overview(columns(&data))),
            ID_ART => {
                let data = self.art[deck].add(index, total, piece)?;
                let len = u24(data.get(..3)?) as usize;
                data.get(3..3 + len)
                    .map(|jpeg| JogEvent::Art(jpeg.to_vec()))
            }
            _ => None,
        };
        event.map(|e| (deck, e))
    }
}

fn u24(b: &[u8]) -> u32 {
    u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16
}

/// The columns of an overview message, without the zero padding after the
/// last one.
fn columns(data: &[u8]) -> Vec<WaveColumn> {
    let mut cols: Vec<WaveColumn> = data
        .get(1..)
        .unwrap_or_default()
        .as_chunks::<COLUMN_LEN>()
        .0
        .iter()
        .map(|c| {
            let v = u16::from_le_bytes([c[0], c[1]]);
            let (r, g, b) = (v >> 11, (v >> 5) & 0x3f, v & 0x1f);
            WaveColumn {
                rgb: [
                    (r * 255 / 31) as u8,
                    (g * 255 / 63) as u8,
                    (b * 255 / 31) as u8,
                ],
                height: c[4],
                inner: c[5],
            }
        })
        .collect();
    let empty = WaveColumn {
        rgb: [0; 3],
        height: 0,
        inner: 0,
    };
    while cols.last() == Some(&empty) {
        cols.pop();
    }
    cols
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deck bus write for deck `deck` (1 to 4) carrying piece `index` of
    /// `total`.
    fn message(deck: u8, seq: u16, id: u8, index: u16, total: u16, piece: &[u8]) -> Vec<u8> {
        let mut bus = vec![0u8; BUS_LEN];
        bus[MSG_PRESENT] = 1;
        bus[MSG_SEQ..MSG_SEQ + 2].copy_from_slice(&seq.to_le_bytes());
        bus[MSG_DISPLAY] = deck << 4;
        bus[MSG_ID] = id;
        bus[MSG_INDEX..MSG_INDEX + 2].copy_from_slice(&index.to_le_bytes());
        bus[MSG_TOTAL..MSG_TOTAL + 2].copy_from_slice(&total.to_le_bytes());
        bus[MSG_DATA..MSG_DATA + piece.len()].copy_from_slice(piece);
        bus
    }

    /// A message split into 58-byte pieces, as the deck program sends it.
    fn pieces(deck: u8, seq0: u16, id: u8, data: &[u8]) -> Vec<Vec<u8>> {
        let total = data.len().div_ceil(MSG_DATA_LEN) as u16;
        data.chunks(MSG_DATA_LEN)
            .enumerate()
            .map(|(i, p)| message(deck, seq0 + i as u16, id, i as u16 + 1, total, p))
            .collect()
    }

    #[test]
    fn a_load_message_gives_the_track_length() {
        let mut feed = JogDisplayFeed::new(0);
        let bus = message(1, 7, ID_LOAD, 1, 1, &[0x00, 0x00, 0x90, 0x9c, 0x00, 0x0a]);
        assert_eq!(
            feed.feed(&bus),
            Some((0, JogEvent::Load { length_ms: 40_080 }))
        );
    }

    #[test]
    fn the_artwork_comes_back_whole_after_its_last_piece() {
        let jpeg: Vec<u8> = (0..300u16).map(|i| i as u8).collect();
        let mut data = vec![44, 1, 0];
        data.extend_from_slice(&jpeg);
        let mut feed = JogDisplayFeed::new(1);
        let mut events: Vec<_> = pieces(2, 100, ID_ART, &data)
            .iter()
            .filter_map(|bus| feed.feed(bus))
            .collect();
        assert_eq!(events.pop(), Some((0, JogEvent::Art(jpeg))));
        assert!(events.is_empty());
    }

    #[test]
    fn a_repeated_write_is_one_piece() {
        let data = vec![5, 0, 0, 1, 2, 3, 4, 5];
        let mut feed = JogDisplayFeed::new(0);
        let bus = &pieces(1, 1, ID_ART, &data)[0];
        assert_eq!(
            feed.feed(bus),
            Some((0, JogEvent::Art(vec![1, 2, 3, 4, 5])))
        );
        assert_eq!(feed.feed(bus), None);
    }

    #[test]
    fn a_missing_piece_drops_the_message() {
        let data = vec![0u8; 200];
        let mut feed = JogDisplayFeed::new(0);
        let all = pieces(1, 1, ID_ART, &data);
        let got: Vec<_> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != 1)
            .filter_map(|(_, bus)| feed.feed(bus))
            .collect();
        assert!(got.is_empty());
    }

    #[test]
    fn a_feed_ignores_the_other_sides_decks() {
        let mut feed = JogDisplayFeed::new(0);
        for (seq, deck) in [(3, 2), (4, 4)] {
            let bus = message(deck, seq, ID_LOAD, 1, 1, &[0, 0, 1, 0, 0]);
            assert_eq!(feed.feed(&bus), None);
        }
    }

    #[test]
    fn a_feed_names_the_deck_of_each_message() {
        let mut feed = JogDisplayFeed::new(0);
        let load = |deck, seq| message(deck, seq, ID_LOAD, 1, 1, &[0, 0, 1, 0, 0]);
        let event = JogEvent::Load { length_ms: 1 };
        assert_eq!(feed.feed(&load(1, 1)), Some((0, event.clone())));
        assert_eq!(feed.feed(&load(3, 2)), Some((1, event)));
    }

    #[test]
    fn two_decks_send_their_pieces_in_turn() {
        let one: Vec<u8> = [3, 0, 0, 1, 1, 1].repeat(20);
        let three: Vec<u8> = [3, 0, 0, 3, 3, 3].repeat(20);
        let (a, b) = (pieces(1, 0, ID_ART, &one), pieces(3, 0, ID_ART, &three));
        let mut feed = JogDisplayFeed::new(0);
        let mut events = Vec::new();
        for (seq, bus) in a.iter().zip(&b).flat_map(|(x, y)| [x, y]).enumerate() {
            let mut bus = bus.clone();
            bus[MSG_SEQ..MSG_SEQ + 2].copy_from_slice(&(seq as u16).to_le_bytes());
            events.extend(feed.feed(&bus));
        }
        assert_eq!(
            events,
            [
                (0, JogEvent::Art(vec![1, 1, 1])),
                (1, JogEvent::Art(vec![3, 3, 3])),
            ]
        );
    }

    #[test]
    fn overview_columns_decode_and_lose_the_padding() {
        // Header, two columns (pure red at height 30, pure blue at 4), padding.
        let mut data = vec![0x80];
        data.extend_from_slice(&[0x00, 0xf8, 0, 0, 30, 12, 0]);
        data.extend_from_slice(&[0x1f, 0x00, 0, 0, 4, 1, 0]);
        data.extend_from_slice(&[0; 20]);
        let mut feed = JogDisplayFeed::new(0);
        let event = pieces(1, 1, ID_OVERVIEW, &data)
            .iter()
            .find_map(|bus| feed.feed(bus))
            .map(|(_, e)| e);
        assert_eq!(
            event,
            Some(JogEvent::Overview(vec![
                WaveColumn {
                    rgb: [255, 0, 0],
                    height: 30,
                    inner: 12
                },
                WaveColumn {
                    rgb: [0, 0, 255],
                    height: 4,
                    inner: 1
                },
            ]))
        );
    }

    #[test]
    fn the_status_names_its_deck_and_reads_its_time() {
        let mut bus = vec![0u8; BUS_LEN];
        let mut record = |id: u8, t: [u8; 4]| {
            bus[RECORD_ID] = id;
            bus[RECORD_ELAPSED..RECORD_ELAPSED + 4].copy_from_slice(&t);
            (status(&bus, 0), status(&bus, 1))
        };
        assert_eq!(
            record(0x31, [1, 2, 0x0b, 0x02]),
            (Some((0, DeckStatus::Elapsed(62_523))), None)
        );
        assert_eq!(
            record(0x11, [0xff, 0xbf, 0xff, 0xff]),
            (Some((1, DeckStatus::Hidden)), None)
        );
        assert_eq!(
            record(0x21, [0, 0, 0, 0]),
            (None, Some((1, DeckStatus::Blank)))
        );
    }

    #[test]
    fn deck_bus_picks_each_sides_slot() {
        let mut frame = vec![0u8; crate::xdjaz::FRAME_LEN];
        frame[at(SLOT_DECK1, 0)] = 1;
        frame[at(SLOT_DECK2, 0)] = 2;
        assert_eq!(deck_bus(&frame, 0).unwrap()[0], 1);
        assert_eq!(deck_bus(&frame, 1).unwrap()[0], 2);
        assert_eq!(deck_bus(&frame[..64], 0), None);
    }
}
