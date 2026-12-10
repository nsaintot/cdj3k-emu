//! Key dimensions the CDJ-3000X and XDJ-AZ slates share, in CDJ-3000X
//! reference units.

/// IN/CUE and OUT: the face's radius, and the lamp ring's width and the gap
/// outside it.
pub(in crate::app) const LOOP_R: f32 = 70.0;
pub(in crate::app) const LOOP_LAMP_STROKE: f32 = 10.0;
pub(in crate::app) const LOOP_LAMP_GAP: f32 = 5.0;
/// RELOOP/EXIT's face radius.
pub(in crate::app) const RELOOP_R: f32 = 55.0;
/// BEAT LOOP 4 and 8: the face's radius, the strokes and the legend size.
pub(in crate::app) const BEAT_LOOP_R: f32 = 50.0;
pub(in crate::app) const BEAT_LOOP_INNER: f32 = 8.0;
pub(in crate::app) const BEAT_LOOP_OUTER: f32 = 4.0;
pub(in crate::app) const BEAT_LOOP_FONT: f32 = 48.0;
/// BEAT JUMP: the key's width, the strokes and the legend size.
pub(in crate::app) const BEAT_JUMP_W: f32 = 130.0;
pub(in crate::app) const BEAT_JUMP_INNER: f32 = 1.0;
pub(in crate::app) const BEAT_JUMP_OUTER: f32 = 4.0;
pub(in crate::app) const BEAT_JUMP_FONT: f32 = 34.0;
/// TRACK SEARCH and SEARCH: the face's radius.
pub(in crate::app) const SEARCH_R: f32 = 60.0;
/// CUE and PLAY/PAUSE: the face's radius, the lamp rim, the gap outside it,
/// the outer stroke, and the legend sizes.
pub(in crate::app) const TRANSPORT_R: f32 = 150.0;
pub(in crate::app) const TRANSPORT_INNER: f32 = 20.0;
pub(in crate::app) const TRANSPORT_GAP: f32 = 10.0;
pub(in crate::app) const TRANSPORT_OUTER: f32 = 5.0;
pub(in crate::app) const CUE_FONT: f32 = 40.0;
pub(in crate::app) const PLAY_FONT: f32 = 38.0;
/// CUE/LOOP CALL, DELETE and MEMORY: the faces' radii. MEMORY takes the CALL
/// keys' strokes.
pub(in crate::app) const CALL_R: f32 = 28.0;
pub(in crate::app) const DELETE_R: f32 = 40.0;
pub(in crate::app) const MEMORY_R: f32 = 25.0;
/// TEMPO RANGE: the face's radius and the strokes.
pub(in crate::app) const TEMPO_RANGE_R: f32 = 28.0;
pub(in crate::app) const TEMPO_RANGE_INNER: f32 = 4.0;
pub(in crate::app) const TEMPO_RANGE_OUTER: f32 = 8.0;
/// MASTER TEMPO: the face's radius, the strokes and the lamp dot's size.
pub(in crate::app) const MASTER_TEMPO_R: f32 = 28.0;
pub(in crate::app) const MASTER_TEMPO_INNER: f32 = 4.0;
pub(in crate::app) const MASTER_TEMPO_OUTER: f32 = 8.0;
pub(in crate::app) const MASTER_TEMPO_FONT: f32 = 100.0;
/// TEMPO RESET: the face's radius, the strokes, the gap between them, and
/// the lamp's width.
pub(in crate::app) const TEMPO_RESET_R: f32 = 28.0;
pub(in crate::app) const TEMPO_RESET_INNER: f32 = 10.0;
pub(in crate::app) const TEMPO_RESET_OUTER: f32 = 5.0;
pub(in crate::app) const TEMPO_RESET_GAP: f32 = 27.0;
pub(in crate::app) const TEMPO_RESET_LED_STROKE: f32 = 12.0;
/// BEAT SYNC, MASTER and KEY SYNC: the key's width and the legend sizes.
pub(in crate::app) const SYNC_W: f32 = 141.0;
pub(in crate::app) const SYNC_FONT: f32 = 28.0;
pub(in crate::app) const SYNC_MASTER_FONT: f32 = 34.0;
/// MASTER's legend sits this far above the key's centre.
pub(in crate::app) const SYNC_MASTER_NUDGE: f32 = -5.0;
/// The keys above the screen: the key's width.
pub(in crate::app) const NAV_KEY_W: f32 = 291.0;
/// The hot cue keys: the key's width, the strokes and the legend size.
pub(in crate::app) const HOT_CUE_W: f32 = 180.0;
pub(in crate::app) const HOT_CUE_INNER: f32 = 1.0;
pub(in crate::app) const HOT_CUE_OUTER: f32 = 4.0;
pub(in crate::app) const HOT_CUE_FONT: f32 = 34.0;
