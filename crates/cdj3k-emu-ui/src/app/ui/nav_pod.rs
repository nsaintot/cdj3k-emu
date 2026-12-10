//! The browse pod shared by the CDJ-3000X and XDJ-AZ slates: four arc keys,
//! a bezel cut flat at their sides, and a toothed knob with a cap. A scroll
//! over the knob turns the browse rotary and a press pushes it. Lengths are in
//! CDJ-3000X reference units, scaled by the pod's own factor.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use cdj3k_emu_panel::Btn;
use egui::{FontFamily, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::ui::draw_vinyl_speed::{
    VINYL_SPEED_KNOB_RADIUS_REF, VINYL_SPEED_STROKE_REF, VINYL_SPEED_TOOTH_TOP_FRAC,
    VINYL_SPEED_VALLEY_SEGMENTS,
};
use crate::app::ui::{
    condensed_family, draw_rotary_control, paint_double_circle_ring, scroll_detents, ArcDecorSpec,
    ArcNotchSpec, DoubleBorderSpec, RotaryControlSpec, RotaryGearSpec, StrokeSpec, UiScale,
    COL_BLACK, COL_BTN, COL_BTN_TEXT, COL_DARK, COL_SILVER, NAV_DETENT_COUNT,
    NAV_SCROLL_PX_PER_TICK,
};
use crate::app::CdjApp;

/// The knob: its valley radius, teeth and outline.
const KNOB_R: f32 = VINYL_SPEED_KNOB_RADIUS_REF;
const TOOTH_AMP: f32 = 15.0;
const TEETH: usize = 12;
const TOOTH_TOP_FRAC: f32 = VINYL_SPEED_TOOTH_TOP_FRAC;
const VALLEY_SEGMENTS: usize = VINYL_SPEED_VALLEY_SEGMENTS;
const KNOB_STROKE: f32 = VINYL_SPEED_STROKE_REF;
/// The bezel round the knob: its gap to the teeth, its width and its
/// outlines.
pub(in crate::app) const BEZEL_GAP: f32 = 12.0;
pub(in crate::app) const BEZEL_WIDTH: f32 = 70.0;
const BEZEL_STROKE: f32 = 6.0;
/// The outer radius of the bezel.
pub(in crate::app) const BEZEL_OUTER_R: f32 = KNOB_R + TOOTH_AMP + BEZEL_GAP + BEZEL_WIDTH;
/// The keys' outer radius, and the angle each key spans from 12 or 6 o'clock.
pub(in crate::app) const KEY_OUTER: f32 = 363.0;
const KEY_SPAN: f32 = 50.0 * PI / 180.0;
/// The keys' double border.
const KEY_INNER_STROKE: f32 = 9.0;
const KEY_OUTER_STROKE: f32 = 6.0;
const KEY_GAP: f32 = 1.5;
/// The arc printed on each key, and the notch arc on BACK, which is shorter
/// and thicker.
const DECOR_R: f32 = 255.0;
const DECOR_STROKE: f32 = 6.0;
const NOTCH_R: f32 = 265.0;
const NOTCH_HALF_ANGLE_DEG: f32 = 12.0;
const NOTCH_STROKE: f32 = 10.0;
/// The cap on the knob and its double ring.
const CAP_R: f32 = 85.0;
const CAP_INNER: f32 = 3.0;
const CAP_OUTER: f32 = 5.0;
const CAP_GAP: f32 = 2.0;
/// The keys' legend size and line height.
const FONT: f32 = 28.0;
const LINE_HEIGHT: f32 = 28.0;
/// The knob's hit area, as a share of its outer radius.
const HIT_R_FRAC: f32 = 1.1;

/// One arc key: its span in screen angles, where 0 points right, π/2 down and
/// -π/2 up; its legend and the legend's nudge; whether the legend is line-spaced
/// and condensed; and whether the key carries the notch arc.
struct PodKey {
    span: (f32, f32),
    legend: &'static str,
    nudge: (f32, f32),
    multiline: bool,
    condensed: bool,
    notch: bool,
    id: &'static str,
    btn: Btn,
}

/// BACK and TAG TRACK above the knob, TRACK FILTER and SHORT CUT below it.
const KEYS: [PodKey; 4] = [
    PodKey {
        span: (-FRAC_PI_2 - KEY_SPAN, -FRAC_PI_2),
        legend: "BACK",
        nudge: (0.0, -30.0),
        multiline: false,
        condensed: false,
        notch: true,
        id: "nav_back",
        btn: Btn::Back,
    },
    PodKey {
        span: (-FRAC_PI_2, -FRAC_PI_2 + KEY_SPAN),
        legend: "TAG TRACK\n/ REMOVE",
        nudge: (45.0, -40.0),
        multiline: true,
        condensed: true,
        notch: false,
        id: "nav_tag_track",
        btn: Btn::TagTrack,
    },
    PodKey {
        span: (FRAC_PI_2, FRAC_PI_2 + KEY_SPAN),
        legend: "▪TRACK\nFILTER\n▬ EDIT",
        nudge: (50.0, 30.0),
        multiline: true,
        condensed: false,
        notch: false,
        id: "nav_track_filter",
        btn: Btn::TrackFilter,
    },
    PodKey {
        span: (FRAC_PI_2 - KEY_SPAN, FRAC_PI_2),
        legend: "SHORT\n  CUT",
        nudge: (40.0, 30.0),
        multiline: true,
        condensed: false,
        notch: false,
        id: "nav_shortcut",
        btn: Btn::Shortcut,
    },
];

/// A browse pod on the screen.
pub(in crate::app) struct NavPod<'a> {
    layout: &'a UiScale,
    /// The pod's size relative to the CDJ-3000X's pod: 1 draws it at the
    /// CDJ-3000X's size.
    scale: f32,
    pub(in crate::app) centre: Pos2,
    /// The knob's valley radius, its teeth's height, and its tooth-top radius.
    r_base: f32,
    tooth_amp: f32,
    pub(in crate::app) r_outer: f32,
    pub(in crate::app) bezel_inner: f32,
    pub(in crate::app) bezel_outer: f32,
    pub(in crate::app) keys_outer: f32,
}

impl<'a> NavPod<'a> {
    /// The pod centred on `centre`, `scale` times the CDJ-3000X's size.
    pub(in crate::app) fn new(layout: &'a UiScale, centre: Pos2, scale: f32) -> Self {
        let u = |v: f32| layout.sc(v) * scale;
        let r_base = u(KNOB_R);
        let tooth_amp = u(TOOTH_AMP);
        let r_outer = r_base + tooth_amp;
        let bezel_inner = r_outer + u(BEZEL_GAP);
        Self {
            layout,
            scale,
            centre,
            r_base,
            tooth_amp,
            r_outer,
            bezel_inner,
            bezel_outer: bezel_inner + u(BEZEL_WIDTH),
            keys_outer: u(KEY_OUTER),
        }
    }

    /// A length in CDJ-3000X reference units, on the screen.
    pub(in crate::app) fn u(&self, v: f32) -> f32 {
        self.layout.sc(v) * self.scale
    }

    /// The width of the keys' border, which straddles their sides.
    pub(in crate::app) fn key_edge(&self) -> f32 {
        self.u(KEY_INNER_STROKE + KEY_GAP * 2.0 + KEY_OUTER_STROKE)
    }

    /// Half the width of the key block, out to the outer edge of its border.
    /// The bezel is cut flat here.
    pub(in crate::app) fn half_width(&self) -> f32 {
        self.bezel_outer * KEY_SPAN.sin() + self.key_edge() * 0.5
    }

    /// Turns a scroll over the knob into rotary detents and a press into
    /// ROTARY PRESS. Returns whether the knob is pressed.
    pub(in crate::app) fn interact(&self, app: &mut CdjApp, ui: &mut egui::Ui) -> bool {
        let hit_r = self.r_outer * HIT_R_FRAC;
        let hit = Rect::from_center_size(self.centre, Vec2::splat(hit_r * 2.0));
        // Sensing drags keeps the pointer captured while the knob is held, so
        // the release is clean; dragging does not turn the knob.
        let resp = ui.interact(hit, ui.id().with("nav_rotary"), Sense::click_and_drag());
        if resp.hovered() {
            // The raw delta still arrives while Ctrl is held, when egui zooms.
            let scroll_y = crate::app::scroll::raw_delta(ui).y;
            if scroll_y != 0.0 {
                let detent = TAU / NAV_DETENT_COUNT;
                let ticks =
                    scroll_detents(&mut app.nav_scroll_accum, scroll_y, NAV_SCROLL_PX_PER_TICK);
                // The rotary counts down for a scroll down.
                for _ in 0..ticks.unsigned_abs() {
                    if ticks > 0 {
                        app.nav_angle += detent;
                        app.rotary = app.rotary.wrapping_sub(1);
                    } else {
                        app.nav_angle -= detent;
                        app.rotary = app.rotary.wrapping_add(1);
                    }
                    app.inject_rotary();
                }
            }
        }
        // Releasing a press while Ctrl is held latches ROTARY PRESS.
        let is_down = resp.is_pointer_button_down_on();
        let ctrl = ui.input(|i| i.modifiers.ctrl);
        let press = app.button(Btn::RotaryPress);
        if let Some(bit) = press {
            app.handle_btn_interaction(is_down, ctrl, bit);
        }
        is_down || press.is_some_and(|bit| app.latched_btns.contains(&bit))
    }

    /// The four arc keys. A legend that is not condensed takes `family`.
    pub(in crate::app) fn draw_keys(
        &self,
        app: &mut CdjApp,
        ui: &mut egui::Ui,
        family: impl Fn(&str) -> FontFamily,
    ) {
        let border = DoubleBorderSpec::from_strokes_with_gap(
            StrokeSpec {
                width: self.u(KEY_INNER_STROKE),
                color: COL_DARK,
            },
            StrokeSpec {
                width: self.u(KEY_OUTER_STROKE),
                color: COL_SILVER,
            },
            self.u(KEY_GAP),
        );
        let decor = ArcDecorSpec {
            radius: self.u(DECOR_R),
            stroke: Stroke::new(self.u(DECOR_STROKE), COL_SILVER),
        };
        let notch = ArcNotchSpec {
            radius: self.u(NOTCH_R),
            half_angle: NOTCH_HALF_ANGLE_DEG * PI / 180.0,
            stroke: Stroke::new(self.u(NOTCH_STROKE), COL_SILVER),
        };
        for key in &KEYS {
            let family = if key.condensed {
                condensed_family()
            } else {
                family(key.legend)
            };
            app.arc_quad_btn(
                ui,
                self.centre,
                self.bezel_outer,
                self.keys_outer,
                key.span.0,
                key.span.1,
                COL_BTN,
                COL_DARK,
                border,
                key.legend,
                self.u(FONT),
                COL_BTN_TEXT,
                Vec2::new(self.u(key.nudge.0), self.u(key.nudge.1)),
                key.multiline.then(|| self.u(LINE_HEIGHT)),
                family,
                Some(decor),
                key.notch.then_some(notch),
                key.id,
                key.btn,
            );
        }
    }

    /// The black bezel between the knob and the keys, cut flat at the key
    /// block's sides, with its outlines. Returns the painter clipped to the
    /// cut.
    pub(in crate::app) fn paint_bezel(&self, p: &egui::Painter) -> egui::Painter {
        let half_w = self.half_width();
        let full = p.clip_rect();
        let clipped = p.with_clip_rect(full.intersect(Rect::from_min_max(
            Pos2::new(self.centre.x - half_w, full.top()),
            Pos2::new(self.centre.x + half_w, full.bottom()),
        )));
        // A circle stroke straddles its radius, so this one fills the ring.
        clipped.circle_stroke(
            self.centre,
            self.bezel_inner,
            Stroke::new(self.bezel_outer - self.bezel_inner, COL_BLACK),
        );
        let outline = Stroke::new(self.u(BEZEL_STROKE), COL_SILVER);
        clipped.circle_stroke(self.centre, self.bezel_outer, outline);
        clipped.circle_stroke(self.centre, self.bezel_inner, outline);
        // Each cut face carries the outline too, its outer edge flush with
        // the key block. A face is a chord of the outer circle.
        let face_x = half_w - outline.width * 0.5;
        let face_half_h = (self.bezel_outer * self.bezel_outer - face_x * face_x)
            .max(0.0)
            .sqrt();
        for side in [-1.0f32, 1.0] {
            let x = self.centre.x + side * face_x;
            p.line_segment(
                [
                    Pos2::new(x, self.centre.y - face_half_h),
                    Pos2::new(x, self.centre.y + face_half_h),
                ],
                outline,
            );
        }
        clipped
    }

    /// The knob at `angle` and its cap, darker while `pressed`.
    pub(in crate::app) fn paint_knob(&self, p: &egui::Painter, angle: f32, pressed: bool) {
        let fill = if pressed { COL_DARK } else { COL_BTN };
        draw_rotary_control(
            p,
            self.centre,
            RotaryControlSpec::gear_only(
                RotaryGearSpec {
                    base_radius: self.r_base,
                    tooth_count: TEETH,
                    tooth_amplitude: self.tooth_amp,
                    tooth_top_fraction: TOOTH_TOP_FRAC,
                    rotation_rad: angle,
                    valley_segments: VALLEY_SEGMENTS,
                    fill,
                    stroke: StrokeSpec {
                        width: self.u(KNOB_STROKE),
                        color: COL_BTN_TEXT,
                    },
                },
                COL_BTN_TEXT,
            ),
        );
        let cap = self.u(CAP_R);
        p.circle_filled(self.centre, cap, fill);
        paint_double_circle_ring(
            p,
            self.centre,
            cap,
            DoubleBorderSpec::from_strokes_with_gap(
                StrokeSpec {
                    width: self.u(CAP_INNER),
                    color: COL_SILVER,
                },
                StrokeSpec {
                    width: self.u(CAP_OUTER),
                    color: COL_SILVER,
                },
                self.u(CAP_GAP),
            ),
        );
    }
}
