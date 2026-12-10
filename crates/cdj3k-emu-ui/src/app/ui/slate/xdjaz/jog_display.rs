//! The XDJ-AZ's jog displays. The deck program sends each deck's track
//! artwork and overview waveform (see
//! [`cdj3k_emu_panel::xdjaz::jog_display`]). [`JogDisplays`] keeps the latest
//! of each per deck and draws each side's display, for the deck that side
//! shows, into a texture the size of the jog LCD framebuffer, which the jog
//! wheel shows in its window.
//!
//! The display shows the artwork in a white ring, on a blue band across the
//! window. A notch in the ring turns once every 1.8 s of playing time, as a
//! record at 33 1/3 rpm. A track without artwork shows its overview waveform
//! in the ring instead, with the playing position.

use std::f32::consts::TAU;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use cdj3k_emu_panel::mosi_frame::{LampState, StepLed};
use cdj3k_emu_panel::xdjaz::jog_display::{
    deck_bus, status, DeckStatus, JogDisplayFeed, JogEvent, WaveColumn,
};
use cdj3k_emu_panel::Lamp;
use cdj3k_emu_streams::ctrl_stream::{CtrlStream, FrameObserver};
use cdj3k_emu_streams::jog_stream::{JOG_FB_H, JOG_FB_W};
use egui::{
    Color32, ColorImage, Mesh, Painter, Rect, Stroke, TextureHandle, TextureId, TextureOptions,
    Vec2,
};

use crate::app::ui::draw_jog::{
    JOG_INNER_LCD_C0_RADIUS, JOG_INNER_LCD_C1_RADIUS, JOG_INNER_LCD_C2_RADIUS_FRAC,
    JOG_INNER_LCD_RECT_HALF_WIDTH_FRAC,
};
use crate::app::ui::{COL_BLUE, COL_BTN_OUTLINED_YELLOW, COL_BTN_TEXT, COL_BTN_WHITE, COL_RED};
use crate::app::CdjApp;

/// The artwork's radius as a share of the ring's outer radius.
const ART_SHARE: f32 = 0.78;
/// Playing time for one turn of the ring's notch, in ms.
const TURN_MS: f32 = 1800.0;
/// Half the notch's width, in radians, and the segments its arcs are drawn
/// with.
const NOTCH_HALF: f32 = 0.12;
const NOTCH_STEPS: u32 = 6;
/// How far the notch reaches past the ring's outer edge, in framebuffer
/// pixels.
const NOTCH_OVERHANG: f32 = 0.5;
/// How long a position runs on past its status record.
const RUN_ON: Duration = Duration::from_millis(250);
/// How long a position must stay the same before the deck counts as stopped.
const STILL: Duration = Duration::from_millis(250);
const RING: Color32 = Color32::from_rgb(240, 240, 240);
/// The band's colour at its middle line and at its top and bottom edges.
const BAND_MID: Color32 = Color32::from_rgb(36, 128, 214);
const BAND_EDGE: Color32 = Color32::from_rgb(8, 52, 112);
/// The background of the overview waveform.
const WAVE_BG: Color32 = Color32::from_rgb(40, 40, 46);
/// An overview column's height for a full column.
const WAVE_FULL: f32 = 40.0;
/// The overview's width, the drop of its base line below the centre, and a
/// full column's height, as shares of the artwork's radius.
const WAVE_WIDTH: f32 = 1.7;
const WAVE_BASE: f32 = 0.45;
const WAVE_HEIGHT: f32 = 0.9;
/// The brightness of a column's part above its brighter lower part, as a
/// share of the column's colour.
const WAVE_OUTER_SHADE: f32 = 0.5;
/// The playing position's line on the overview, in framebuffer pixels.
const PLAYHEAD_WIDTH: f32 = 1.5;
/// The fastest playing rate a position runs on at, in playing ms per ms.
const MAX_RATE: f32 = 4.0;
/// The longest time between two status records, and the longest step
/// between their positions, that still sets a rate, in ms.
const MAX_STEP_MS: f32 = 1000.0;

/// What one deck's display shows.
#[derive(Clone, Default)]
struct Display {
    art: Option<Arc<Art>>,
    overview: Arc<Vec<WaveColumn>>,
    length_ms: u32,
    /// Whether the deck has a track: set by a load message with a length or
    /// by a status record with a time, cleared by an unload message.
    loaded: bool,
    clock: Clock,
}

/// One side's display: its two decks, in `SIDE_DECKS` order, and the one
/// it shows.
#[derive(Clone, Default)]
struct Side {
    decks: [Display; 2],
    shown: usize,
    /// Whether each deck's last status record said the side shows the other
    /// deck.
    hidden: [bool; 2],
    /// Counts changes to the texture's content, so a display is drawn again
    /// only after one. The playing position is drawn over the texture.
    version: u64,
}

impl Side {
    /// The deck the side shows.
    fn display(&self) -> &Display {
        &self.decks[self.shown]
    }

    /// Takes deck `deck`'s status record. Returns whether the texture's
    /// content changed.
    fn record(&mut self, deck: usize, status: DeckStatus, now: Instant) -> bool {
        self.hidden[deck] = status == DeckStatus::Hidden;
        let mut changed = false;
        // A record for one deck can be hidden while the other deck's record
        // is still to come, so the side switches only once the other deck's
        // record is hidden too.
        if !self.hidden[deck] && self.hidden[1 - deck] && self.shown != deck {
            self.shown = deck;
            changed = true;
        }
        if let DeckStatus::Elapsed(ms) = status {
            let d = &mut self.decks[deck];
            d.clock.update(ms, now);
            // The load message can come before the window opened.
            changed |= !d.loaded;
            d.loaded = true;
        }
        changed
    }

    /// Takes a whole message for deck `deck`, with its artwork decoded.
    fn message(&mut self, deck: usize, event: JogEvent, art: Option<Arc<Art>>) {
        let d = &mut self.decks[deck];
        match event {
            JogEvent::Load { length_ms } => {
                *d = Display {
                    length_ms,
                    loaded: length_ms > 0,
                    ..Display::default()
                };
            }
            JogEvent::Overview(columns) => d.overview = Arc::new(columns),
            JogEvent::Art(_) => d.art = art,
        }
    }
}

/// A deck's playing position. Its status record arrives about every 100 ms;
/// between records the position runs on at the rate the last ones showed.
#[derive(Clone, Copy)]
struct Clock {
    ms: u32,
    at: Instant,
    /// Playing ms per ms of real time: 1 at normal speed, 0 while stopped.
    rate: f32,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            ms: 0,
            at: Instant::now(),
            rate: 0.0,
        }
    }
}

impl Clock {
    fn update(&mut self, ms: u32, now: Instant) {
        let dt = now.saturating_duration_since(self.at);
        if ms == self.ms {
            if dt > STILL {
                self.rate = 0.0;
            }
            return;
        }
        let step = ms as f32 - self.ms as f32;
        let dt_ms = dt.as_secs_f32() * 1000.0;
        // A jump, such as a cue, starts the rate again from the next record.
        let rate = if dt_ms > 0.0 && dt_ms < MAX_STEP_MS && step.abs() < MAX_STEP_MS {
            (step / dt_ms).clamp(-MAX_RATE, MAX_RATE)
        } else {
            0.0
        };
        self.rate = if self.rate == 0.0 || rate == 0.0 {
            rate
        } else {
            (self.rate + rate) / 2.0
        };
        self.ms = ms;
        self.at = now;
    }

    /// The position at `now`, in ms.
    fn ms_at(&self, now: Instant) -> f32 {
        let run = now.saturating_duration_since(self.at).min(RUN_ON);
        self.ms as f32 + self.rate * run.as_secs_f32() * 1000.0
    }
}

/// A decoded artwork, 3 bytes a pixel.
struct Art {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

/// Both sides' jog displays.
pub(in crate::app) struct JogDisplays {
    shared: Arc<Mutex<[Side; 2]>>,
    textures: [Option<TextureHandle>; 2],
    drawn: [Option<u64>; 2],
}

impl JogDisplays {
    /// Reads the displays' messages from every MOSI frame `ctrl` receives.
    pub(in crate::app) fn attach(ctrl: &CtrlStream) -> Self {
        let shared = Arc::new(Mutex::new(<[Side; 2]>::default()));
        ctrl.set_frame_observer(Some(observer(Arc::clone(&shared))));
        Self {
            shared,
            textures: [None, None],
            drawn: [None, None],
        }
    }

    /// Stops reading the displays' messages.
    pub(in crate::app) fn detach(self, ctrl: &CtrlStream) {
        ctrl.set_frame_observer(None);
    }

    /// Clears both displays, as when the guest starts again.
    pub(in crate::app) fn clear(&self) {
        for s in lock(&self.shared).iter_mut() {
            *s = Side {
                version: s.version + 1,
                ..Side::default()
            };
        }
    }

    /// Draws each display whose content changed since the last call.
    pub(in crate::app) fn refresh(&mut self, ctx: &egui::Context) {
        let changed: Vec<(usize, u64, Display)> = {
            let shared = lock(&self.shared);
            (0..2)
                .filter(|&i| self.drawn[i] != Some(shared[i].version))
                .map(|i| (i, shared[i].version, shared[i].display().clone()))
                .collect()
        };
        for (i, version, d) in changed {
            self.drawn[i] = Some(version);
            let image = compose(&d);
            match &mut self.textures[i] {
                Some(tex) => tex.set(image, TextureOptions::LINEAR),
                slot => {
                    *slot = Some(ctx.load_texture(
                        format!("xdjaz-jog-{i}"),
                        image,
                        TextureOptions::LINEAR,
                    ))
                }
            }
        }
    }

    /// Draws the moving parts over side `side`'s display, whose framebuffer
    /// is drawn at `rect`: the ring's notch, and the playing position on an
    /// overview waveform.
    pub(in crate::app) fn paint_overlay(&self, p: &Painter, side: usize, rect: Rect) {
        let shared = lock(&self.shared);
        let d = shared[side].display();
        if !d.loaded {
            return;
        }
        let ms = d.clock.ms_at(Instant::now());
        if d.clock.rate != 0.0 {
            p.ctx().request_repaint();
        }
        let g = Geometry::new();
        let scale = rect.width() / JOG_FB_W as f32;
        let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;

        let notch = (ms / TURN_MS).rem_euclid(1.0) * TAU;
        let mut mesh = Mesh::default();
        for i in 0..=NOTCH_STEPS {
            let a = notch - NOTCH_HALF + 2.0 * NOTCH_HALF * i as f32 / NOTCH_STEPS as f32;
            let (sin, cos) = a.sin_cos();
            for r in [g.art, g.ring + NOTCH_OVERHANG] {
                let pos = at(g.centre.0 + r * sin, g.centre.1 - r * cos);
                mesh.colored_vertex(pos, Color32::BLACK);
            }
        }
        for k in (0..2 * NOTCH_STEPS).step_by(2) {
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k + 1, k + 3, k + 2);
        }
        p.add(mesh);

        if d.art.is_none() && d.length_ms > 0 {
            if let Some(w) = Wave::new(d, &g) {
                let x = w.left + w.width * (ms / d.length_ms as f32).clamp(0.0, 1.0);
                let line = Stroke::new(PLAYHEAD_WIDTH * scale, Color32::WHITE);
                p.line_segment([at(x, w.top()), at(x, w.base)], line);
            }
        }
    }

    /// Side `side`'s display texture, once it has been drawn.
    pub(in crate::app) fn texture(&self, side: usize) -> Option<TextureId> {
        self.textures[side].as_ref().map(TextureHandle::id)
    }
}

impl CdjApp {
    /// The colours of the XDJ-AZ display's SLIP, VINYL, SYNC and MASTER
    /// labels for the active deck. Each label takes its key's colour while the
    /// key's lamp is on: SLIP at any level (it blinks while slip is on), the
    /// others at full level, since dim means off for them.
    pub(in crate::app) fn xdjaz_jog_label_colours(&self) -> [Color32; 4] {
        let level = |lamp| match self.deck_lamp(lamp) {
            Some(LampState::Step(StepLed::Full)) => 2,
            Some(LampState::Step(StepLed::Medium)) => 1,
            _ => 0,
        };
        let label = |lit: bool, colour| if lit { colour } else { COL_BTN_TEXT };
        [
            label(level(Lamp::Slip) > 0, COL_RED),
            label(level(Lamp::JogModeVinyl) > 1, COL_BLUE),
            label(level(Lamp::BeatSync) > 1, COL_BTN_WHITE),
            label(level(Lamp::Master) > 1, COL_BTN_OUTLINED_YELLOW),
        ]
    }
}

/// Locks the displays' shared state. A panic on the stream thread while it
/// held the lock leaves the state usable, so the poison is ignored.
fn lock(shared: &Mutex<[Side; 2]>) -> MutexGuard<'_, [Side; 2]> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn observer(shared: Arc<Mutex<[Side; 2]>>) -> FrameObserver {
    let mut feeds = [JogDisplayFeed::new(0), JogDisplayFeed::new(1)];
    Box::new(move |frame: &[u8]| {
        for (side, feed) in feeds.iter_mut().enumerate() {
            // A frame of another model's length, read before the stream took
            // the XDJ-AZ's, holds no deck bus.
            let Some(bus) = deck_bus(frame, side) else {
                return;
            };
            let event = feed.feed(bus);
            let record = status(bus, side);
            // Decode outside the lock.
            let art = match &event {
                Some((_, JogEvent::Art(jpeg))) => decode(jpeg).map(Arc::new),
                _ => None,
            };
            if event.is_none() && record.is_none() {
                continue;
            }
            let mut sides = lock(&shared);
            let s = &mut sides[side];
            let mut changed = false;
            if let Some((deck, event)) = event {
                s.message(deck, event, art);
                changed = true;
            }
            if let Some((deck, status)) = record {
                changed |= s.record(deck, status, Instant::now());
            }
            if changed {
                s.version += 1;
            }
        }
    })
}

/// Decodes an artwork to RGB, or `None` if it is not a JPEG this decoder
/// reads.
fn decode(jpeg: &[u8]) -> Option<Art> {
    let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(jpeg));
    let pixels = decoder.decode().ok()?;
    let (width, height) = decoder.dimensions()?;
    let rgb = match decoder.output_colorspace()?.num_components() {
        3 => pixels,
        1 => pixels.iter().flat_map(|&v| [v, v, v]).collect(),
        4 => pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        _ => return None,
    };
    (rgb.len() == width * height * 3).then_some(Art { width, height, rgb })
}

/// The display's geometry in framebuffer pixels, from the jog window's.
struct Geometry {
    centre: (f32, f32),
    band_half: f32,
    ring: f32,
    art: f32,
}

impl Geometry {
    fn new() -> Self {
        let (w, h) = (JOG_FB_W as f32, JOG_FB_H as f32);
        // The framebuffer's diagonal spans the c0 circle.
        let px = (w * w + h * h).sqrt() / (2.0 * JOG_INNER_LCD_C0_RADIUS);
        let ring = JOG_INNER_LCD_C1_RADIUS * JOG_INNER_LCD_C2_RADIUS_FRAC * px;
        Self {
            centre: (w / 2.0, h / 2.0),
            band_half: JOG_INNER_LCD_C1_RADIUS * JOG_INNER_LCD_RECT_HALF_WIDTH_FRAC * px,
            ring,
            art: ring * ART_SHARE,
        }
    }
}

/// Draws one display.
fn compose(d: &Display) -> ColorImage {
    let g = Geometry::new();
    let mut image = ColorImage::filled([JOG_FB_W, JOG_FB_H], Color32::BLACK);
    let wave = Wave::new(d, &g);
    for y in 0..JOG_FB_H {
        for x in 0..JOG_FB_W {
            let dx = x as f32 + 0.5 - g.centre.0;
            let dy = y as f32 + 0.5 - g.centre.1;
            let r = dx.hypot(dy);
            // Outside in: the band, the ring, then the artwork or waveform.
            // The band fills the whole framebuffer, in its edge colour past
            // its edges; the jog wheel shows only the band's height.
            let t = (dy.abs() / g.band_half).min(1.0);
            let mut c = BAND_EDGE.lerp_to_gamma(BAND_MID, 1.0 - t * t);
            if d.loaded {
                c = blend(c, RING, cover(g.ring - r));
                let inner = match (&d.art, &wave) {
                    (Some(art), _) => sample(art, dx / g.art, dy / g.art),
                    (None, Some(w)) => w.colour(x as f32 + 0.5, y as f32 + 0.5),
                    (None, None) => Color32::BLACK,
                };
                c = blend(c, inner, cover(g.art - r));
            } else {
                c = blend(c, Color32::BLACK, cover(g.ring - r));
            }
            image.pixels[y * JOG_FB_W + x] = c;
        }
    }
    image
}

/// How much of a pixel lies inside an edge `inside` pixels away (negative
/// outside).
fn cover(inside: f32) -> f32 {
    (inside + 0.5).clamp(0.0, 1.0)
}

fn blend(under: Color32, over: Color32, t: f32) -> Color32 {
    under.lerp_to_gamma(over, t)
}

/// The artwork's pixel at (u, v), each from -1 to 1 across the circle.
fn sample(art: &Art, u: f32, v: f32) -> Color32 {
    let x = (((u + 1.0) * 0.5 * art.width as f32) as usize).min(art.width - 1);
    let y = (((v + 1.0) * 0.5 * art.height as f32) as usize).min(art.height - 1);
    let i = (y * art.width + x) * 3;
    Color32::from_rgb(art.rgb[i], art.rgb[i + 1], art.rgb[i + 2])
}

/// The overview waveform in the ring: the columns rise from a base line under
/// the centre.
struct Wave<'a> {
    columns: &'a [WaveColumn],
    left: f32,
    width: f32,
    base: f32,
    unit: f32,
}

impl<'a> Wave<'a> {
    fn new(d: &'a Display, g: &Geometry) -> Option<Self> {
        if d.overview.is_empty() {
            return None;
        }
        let width = WAVE_WIDTH * g.art;
        Some(Self {
            columns: &d.overview,
            left: g.centre.0 - width / 2.0,
            width,
            base: g.centre.1 + WAVE_BASE * g.art,
            unit: WAVE_HEIGHT * g.art / WAVE_FULL,
        })
    }

    /// The top of a full column.
    fn top(&self) -> f32 {
        self.base - WAVE_FULL * self.unit
    }

    fn colour(&self, x: f32, y: f32) -> Color32 {
        let t = (x - self.left) / self.width;
        if !(0.0..1.0).contains(&t) || y > self.base {
            return WAVE_BG;
        }
        let col = self.columns[(t * self.columns.len() as f32) as usize];
        let [r, g, b] = col.rgb;
        let colour = Color32::from_rgb(r, g, b);
        let height = (self.base - y) / self.unit;
        if height < f32::from(col.inner.min(col.height)) {
            colour
        } else if height < f32::from(col.height) {
            colour.gamma_multiply(WAVE_OUTER_SHADE)
        } else {
            WAVE_BG
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(image: &ColorImage, x: f32, y: f32) -> Color32 {
        image.pixels[y as usize * JOG_FB_W + x as usize]
    }

    #[test]
    fn an_empty_display_shows_only_the_band() {
        let g = Geometry::new();
        let image = compose(&Display::default());
        let (cx, cy) = g.centre;
        assert_eq!(pixel(&image, cx, cy), Color32::BLACK);
        assert_eq!(pixel(&image, cx + g.ring + 10.0, cy), BAND_MID);
        assert_eq!(pixel(&image, 0.0, 0.0), BAND_EDGE);
    }

    fn elapsed(side: &mut Side, deck: usize, ms: u32) -> bool {
        side.record(deck, DeckStatus::Elapsed(ms), Instant::now())
    }

    #[test]
    fn a_side_shows_the_deck_its_records_show() {
        let mut side = Side::default();
        side.message(1, JogEvent::Load { length_ms: 90_000 }, None);
        assert!(!side.record(1, DeckStatus::Hidden, Instant::now()));
        assert!(elapsed(&mut side, 0, 1000));
        assert_eq!(side.shown, 0);
        // The left side switches to deck 3: deck 1's record turns hidden
        // and deck 1 keeps its track.
        assert!(!side.record(0, DeckStatus::Hidden, Instant::now()));
        assert!(elapsed(&mut side, 1, 2000));
        assert_eq!(side.shown, 1);
        assert!(side.decks[0].loaded);
    }

    #[test]
    fn a_blank_record_keeps_the_track_and_an_unload_clears_it() {
        let mut side = Side::default();
        side.message(0, JogEvent::Load { length_ms: 90_000 }, None);
        elapsed(&mut side, 0, 5000);
        assert!(!side.record(0, DeckStatus::Blank, Instant::now()));
        assert!(side.display().loaded);
        assert_eq!(side.display().clock.ms, 5000);
        side.message(0, JogEvent::Load { length_ms: 0 }, None);
        assert!(!side.display().loaded);
    }

    #[test]
    fn a_loaded_track_shows_its_artwork_in_the_ring() {
        let g = Geometry::new();
        let display = Display {
            art: Some(Arc::new(Art {
                width: 2,
                height: 2,
                rgb: vec![200, 0, 0, 200, 0, 0, 0, 0, 200, 0, 0, 200],
            })),
            loaded: true,
            ..Display::default()
        };
        let image = compose(&display);
        let (cx, cy) = g.centre;
        assert_eq!(
            pixel(&image, cx, cy - g.art / 2.0),
            Color32::from_rgb(200, 0, 0)
        );
        assert_eq!(
            pixel(&image, cx, cy + g.art / 2.0),
            Color32::from_rgb(0, 0, 200)
        );
        let mid_ring = (g.ring + g.art) / 2.0;
        assert_eq!(pixel(&image, cx, cy - mid_ring), RING);
        assert_eq!(pixel(&image, cx + mid_ring, cy), RING);
    }

    #[test]
    fn a_track_without_artwork_shows_its_overview() {
        let g = Geometry::new();
        let column = WaveColumn {
            rgb: [0, 255, 0],
            height: 40,
            inner: 20,
        };
        let display = Display {
            overview: Arc::new(vec![column; 100]),
            length_ms: 1000,
            loaded: true,
            ..Display::default()
        };
        let image = compose(&display);
        let wave = Wave::new(&display, &g).unwrap();
        let (cx, _) = g.centre;
        let x = cx - g.art / 2.0;
        assert_eq!(
            pixel(&image, x, wave.base - 2.0),
            Color32::from_rgb(0, 255, 0)
        );
        assert_eq!(
            pixel(&image, x, wave.base - 30.0 * wave.unit),
            Color32::from_rgb(0, 255, 0).gamma_multiply(WAVE_OUTER_SHADE)
        );
        assert_eq!(pixel(&image, x, wave.top() - 2.0), WAVE_BG);
    }

    fn after(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn a_playing_position_runs_on_between_records() {
        let t0 = Instant::now();
        let mut clock = Clock {
            ms: 0,
            at: t0,
            rate: 0.0,
        };
        clock.update(100, after(t0, 100));
        assert_eq!(clock.ms_at(after(t0, 150)), 150.0);
        // It runs on for RUN_ON at most.
        assert_eq!(clock.ms_at(after(t0, 5000)), 350.0);
    }

    #[test]
    fn a_position_that_holds_still_stops() {
        let t0 = Instant::now();
        let mut clock = Clock {
            ms: 100,
            at: t0,
            rate: 1.0,
        };
        clock.update(100, after(t0, 100));
        assert_eq!(clock.rate, 1.0);
        clock.update(100, after(t0, 300));
        assert_eq!(clock.rate, 0.0);
        assert_eq!(clock.ms_at(after(t0, 400)), 100.0);
    }

    #[test]
    fn a_jump_does_not_set_a_rate() {
        let t0 = Instant::now();
        let mut clock = Clock {
            ms: 0,
            at: t0,
            rate: 1.0,
        };
        clock.update(30_000, after(t0, 100));
        assert_eq!(clock.rate, 0.0);
        assert_eq!(clock.ms_at(after(t0, 200)), 30_000.0);
    }

    #[test]
    fn decode_reads_a_jpeg() {
        let jpeg = include_bytes!("../../../../../tests/fixtures/xdjaz-jog-art.jpg");
        let art = decode(jpeg).unwrap();
        assert_eq!((art.width, art.height), (181, 181));
        assert_eq!(art.rgb.len(), 181 * 181 * 3);
    }
}
