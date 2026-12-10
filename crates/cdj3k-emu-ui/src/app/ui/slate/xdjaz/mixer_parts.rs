//! The mixer's knobs, faders, level meters, effect selector, X-PAD strip and
//! outlined keys, drawn in the DJM-A9 slate's style: dark bodies with silver
//! outlines, silver level knobs, white pointers and fader bands, black meter
//! wells with hollow silver cells, and dark unlit lamps. Their shapes and
//! sizes come from the drawing, and every length here is in drawing units.

use egui::{Color32, Pos2, Rect, Shape, Stroke, Vec2};

use super::keys::collect_legend;
use super::layout::{self, Spot};
use super::paint::{len, pt, rect, stroke, DIGIT_HEIGHT, FINE, PRINT};
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::{
    compass_unit, draw_rotary_control_collect, RotaryControlSpec, RotaryGearSpec, StrokeSpec,
    UiScale, COL_BLACK, COL_BTN, COL_DARK, COL_SILVER, COL_WHITE,
};

/// The width of a part's silver outline.
const OUTLINE: f32 = 1.0;

/// A knob, measured from its centre.
#[derive(Clone, Copy)]
pub(super) struct Knob {
    /// The radius of the skirt round the knob's foot, or 0 for a knob
    /// without one.
    pub skirt: f32,
    pub knurl: Knurl,
    /// The radius of the smooth top inside the knurl, or 0 for a knob
    /// without one.
    pub cap: f32,
    /// The colour of the knurl and the top.
    pub body: Color32,
    /// The pointer's width, and how far it reaches from the centre.
    pub pointer: (f32, f32),
    /// The width of the groove round the pointer, or 0 for a pointer without
    /// one.
    pub groove: f32,
    pub scale: Option<KnobScale>,
}

/// A knob's knurled grip.
#[derive(Clone, Copy)]
pub(super) struct Knurl {
    /// The radii of its valleys and of its teeth.
    pub radii: (f32, f32),
    /// The share of a tooth's pitch that its flat top takes.
    pub top: f32,
    /// The segments of each valley's curve: 2 for a shallow valley and 5 for
    /// a round one.
    pub valley_segments: usize,
    /// Whether a valley sits under the pointer. Otherwise a tooth does.
    pub valley_at_pointer: bool,
}

/// The scale printed round a knob.
#[derive(Clone, Copy)]
pub(super) struct KnobScale {
    /// The dots every 30 degrees from -120 to 120: the radius of their ring
    /// and their diameter.
    pub dots: (f32, f32),
    /// The lines at either end of the travel, at -150 and 150 degrees: their
    /// inner and outer radii.
    pub ends: (f32, f32),
    /// Whether a line like the end lines marks 12 o'clock instead of a dot,
    /// for a knob with a centre detent.
    pub centre_line: bool,
}

/// The width of a knob scale's lines.
const SCALE_LINE: f32 = 2.2;
/// A knob scale's dots, in degrees clockwise from 12 o'clock: the count, the
/// first dot's angle, and the pitch between dots. The end lines sit at plus
/// and minus [`SCALE_END`].
const SCALE_DOTS: usize = 9;
const SCALE_FIRST_DOT: f32 = -120.0;
const SCALE_DOT_PITCH: f32 = 30.0;
const SCALE_END: f32 = 150.0;

/// The knurl of HI, MID, LOW and the other large knobs.
const LARGE_KNURL: Knurl = Knurl {
    radii: (26.8, 31.65),
    top: 0.5,
    valley_segments: 2,
    valley_at_pointer: false,
};
/// The knurl of TRIM and the level knobs.
const SMALL_KNURL: Knurl = Knurl {
    radii: (22.3, 25.7),
    top: 0.5,
    valley_segments: 2,
    valley_at_pointer: false,
};
const LARGE_SCALE: KnobScale = KnobScale {
    dots: (45.85, 4.7),
    ends: (34.6, 49.2),
    centre_line: true,
};

/// HI, MID and LOW, and the other large knobs with a centre detent.
pub(super) const EQ_KNOB: Knob = Knob {
    skirt: 37.5,
    knurl: LARGE_KNURL,
    cap: 0.0,
    body: COL_BTN,
    pointer: (5.6, 36.4),
    groove: 0.0,
    scale: Some(LARGE_SCALE),
};
/// Headphones LEVEL: a large knob whose scale has a dot at 12 o'clock.
pub(super) const LARGE_LEVEL_KNOB: Knob = Knob {
    scale: Some(KnobScale {
        centre_line: false,
        ..LARGE_SCALE
    }),
    ..EQ_KNOB
};
/// BEAT FX TIME, which has no scale.
pub(super) const TIME_KNOB: Knob = Knob {
    scale: None,
    ..EQ_KNOB
};
/// TRIM.
pub(super) const TRIM_KNOB: Knob = Knob {
    skirt: 32.9,
    knurl: SMALL_KNURL,
    cap: 20.25,
    body: COL_SILVER,
    pointer: (5.0, 29.4),
    groove: 0.0,
    scale: Some(KnobScale {
        dots: (40.1, 3.4),
        ends: (28.6, 43.2),
        centre_line: false,
    }),
};
/// The MIC LEVEL knobs, MASTER LEVEL and BOOTH LEVEL.
pub(super) const LEVEL_KNOB: Knob = Knob {
    pointer: (4.8, 27.3),
    scale: Some(KnobScale {
        dots: (39.9, 4.7),
        ends: (30.6, 42.4),
        centre_line: false,
    }),
    ..TRIM_KNOB
};
/// COLOR: a large knurled knob without a skirt, whose pointer sits in a
/// groove.
pub(super) const COLOR_KNOB: Knob = Knob {
    skirt: 0.0,
    knurl: Knurl {
        radii: (39.5, 41.45),
        top: 0.42,
        valley_segments: 5,
        valley_at_pointer: true,
    },
    cap: 32.1,
    body: COL_BTN,
    pointer: (6.6, 43.8),
    groove: 2.3,
    scale: None,
};

/// A knob at `spot`'s centre with its pointer `pointer` degrees clockwise
/// from 12 o'clock, over its scale.
pub(super) fn collect_knob(
    list: &mut ShapeList,
    layout: &UiScale,
    spot: Spot,
    knob: &Knob,
    pointer: f32,
) {
    let centre = pt(layout, spot.x, spot.y);
    let outline = stroke(layout, OUTLINE, COL_SILVER);
    if let Some(scale) = &knob.scale {
        collect_knob_scale(list, layout, centre, scale);
    }
    if knob.skirt > 0.0 {
        list.circle_filled(centre, len(layout, knob.skirt), COL_DARK);
        list.circle_stroke(centre, len(layout, knob.skirt), outline);
    }

    let knurl = &knob.knurl;
    let (valley, tip) = knurl.radii;
    // A tooth is centred half a pitch after the gear's rotation, counted from
    // 3 o'clock; the pointer is counted from 12 o'clock.
    let pitch = 360.0 / KNURL_TEETH as f32;
    let phase = if knurl.valley_at_pointer {
        0.0
    } else {
        pitch * 0.5
    };
    draw_rotary_control_collect(
        list,
        centre,
        RotaryControlSpec::gear_only(
            RotaryGearSpec {
                base_radius: len(layout, valley),
                tooth_count: KNURL_TEETH,
                tooth_amplitude: len(layout, tip - valley),
                tooth_top_fraction: knurl.top,
                valley_segments: knurl.valley_segments,
                rotation_rad: (pointer - 90.0 - phase).to_radians(),
                fill: knob.body,
                stroke: StrokeSpec {
                    width: outline.width,
                    color: COL_SILVER,
                },
            },
            COL_SILVER,
        ),
    );
    if knob.cap > 0.0 {
        list.circle_filled(centre, len(layout, knob.cap), knob.body);
        list.circle_stroke(centre, len(layout, knob.cap), outline);
    }

    let (width, reach) = knob.pointer;
    let tip = centre + compass_unit(pointer) * len(layout, reach - width * 0.5);
    if knob.groove > 0.0 {
        let half = len(layout, width * 0.5 + knob.groove);
        list.add(Shape::convex_polygon(
            pill(centre, tip, half),
            COL_DARK,
            outline,
        ));
    }
    list.add(Shape::convex_polygon(
        pill(centre, tip, len(layout, width * 0.5)),
        COL_WHITE,
        Stroke::NONE,
    ));
}

/// The teeth round every knob's knurl.
const KNURL_TEETH: usize = 12;

fn collect_knob_scale(list: &mut ShapeList, layout: &UiScale, centre: Pos2, scale: &KnobScale) {
    let (ring, dot) = scale.dots;
    for i in 0..SCALE_DOTS {
        if i == SCALE_DOTS / 2 && scale.centre_line {
            continue;
        }
        let deg = SCALE_FIRST_DOT + SCALE_DOT_PITCH * i as f32;
        list.circle_filled(
            centre + compass_unit(deg) * len(layout, ring),
            len(layout, dot * 0.5),
            PRINT,
        );
    }
    let (inner, outer) = scale.ends;
    let line = stroke(layout, SCALE_LINE, PRINT);
    let lines: &[f32] = if scale.centre_line {
        &[-SCALE_END, 0.0, SCALE_END]
    } else {
        &[-SCALE_END, SCALE_END]
    };
    for &deg in lines {
        let d = compass_unit(deg);
        list.line_segment(
            [
                centre + d * len(layout, inner),
                centre + d * len(layout, outer),
            ],
            line,
        );
    }
}

/// The outline of a bar `2 * half` wide with round ends centred on `a` and
/// `b`.
fn pill(a: Pos2, b: Pos2, half: f32) -> Vec<Pos2> {
    const STEPS: usize = 8;
    let along = (b - a).normalized();
    let base = along.y.atan2(along.x);
    let half_turn = |centre: Pos2, from: f32| {
        (0..=STEPS).map(move |i| {
            let angle = from + std::f32::consts::PI * i as f32 / STEPS as f32;
            centre + Vec2::angled(angle) * half
        })
    };
    let quarter = std::f32::consts::FRAC_PI_2;
    half_turn(b, base - quarter)
        .chain(half_turn(a, base + quarter))
        .collect()
}

/// COLOR's two printed arcs, mirrored about 12 o'clock and thin at the top:
/// at each end of an arc, its angle from 12 o'clock and the radius and width
/// of its middle line.
const COLOR_ARC: [(f32, f32, f32); 2] = [(3.8, 51.85, 3.3), (147.3, 52.4, 8.4)];
const COLOR_ARC_STEPS: usize = 32;

/// The arcs printed round COLOR, drawn as the DJM-A9 draws its COLOR arcs:
/// short segments whose width grows towards the ends.
pub(super) fn collect_color_arcs(list: &mut ShapeList, layout: &UiScale, spot: Spot) {
    let centre = pt(layout, spot.x, spot.y);
    let [(a0, r0, w0), (a1, r1, w1)] = COLOR_ARC;
    for side in [-1.0f32, 1.0] {
        let at = |t: f32| {
            let deg = side * (a0 + (a1 - a0) * t);
            centre + compass_unit(deg) * len(layout, r0 + (r1 - r0) * t)
        };
        for i in 0..COLOR_ARC_STEPS {
            let t0 = i as f32 / COLOR_ARC_STEPS as f32;
            let t1 = (i + 1) as f32 / COLOR_ARC_STEPS as f32;
            let width = w0 + (w1 - w0) * (t0 + t1) * 0.5;
            list.line_segment([at(t0), at(t1)], stroke(layout, width, PRINT));
        }
    }
}

/// A fader's rail: black and rounded, with a dark outline. The rounding and
/// the outline are shares of the rail's width.
pub(super) fn collect_rail(list: &mut ShapeList, slot: Rect) {
    let short = slot.width().min(slot.height());
    let rounding = short * RAIL_ROUNDING;
    list.rect_filled(slot, rounding, COL_BLACK);
    list.rect_stroke(slot, rounding, Stroke::new(short * RAIL_OUTLINE, COL_BTN));
}

/// A rail's rounding and outline width, and a fader head's, as shares of
/// their short side.
const RAIL_ROUNDING: f32 = 0.15;
const RAIL_OUTLINE: f32 = 0.1;
const HEAD_ROUNDING: f32 = 0.05;
const HEAD_OUTLINE: f32 = 0.05;

/// A fader's head: dark with a silver outline, and a white band
/// `band` drawing units in size across its middle. The rounding and the
/// outline are shares of the head's short side.
pub(super) fn collect_fader_head(list: &mut ShapeList, layout: &UiScale, head: Rect, band: Vec2) {
    let short = head.width().min(head.height());
    let rounding = short * HEAD_ROUNDING;
    list.rect_filled(head, rounding, COL_DARK);
    list.rect_stroke(
        head,
        rounding,
        Stroke::new(short * HEAD_OUTLINE, COL_SILVER),
    );
    list.rect_filled(
        Rect::from_center_size(
            head.center(),
            Vec2::new(len(layout, band.x), len(layout, band.y)),
        ),
        0.0,
        COL_WHITE,
    );
}

/// A level meter's well: black, with a silver outline.
pub(super) fn collect_meter_well(
    list: &mut ShapeList,
    layout: &UiScale,
    well: Rect,
    rounding: f32,
) {
    let rounding = len(layout, rounding);
    list.rect_filled(well, rounding, COL_BLACK);
    list.rect_stroke(well, rounding, stroke(layout, OUTLINE, COL_SILVER));
}

/// One unlit cell of a level meter: a hollow silver box.
pub(super) fn collect_meter_cell(list: &mut ShapeList, layout: &UiScale, cell: Rect) {
    list.rect_stroke(cell, 0.0, stroke(layout, METER_CELL_LINE, COL_SILVER));
}

/// The width of a meter cell's outline.
const METER_CELL_LINE: f32 = 0.8;

/// The effect selector's radii: the silver ring, the dark disc inside it,
/// and the inner silver ring.
const SELECTOR_RING: f32 = 37.9;
const SELECTOR_DISC: f32 = 32.1;
const SELECTOR_INNER_RING: f32 = 28.5;
/// The grip lines along the pointer: their distance from the pointer's line,
/// and the radius at which they end.
const SELECTOR_GRIPS: (f32, f32) = (11.1, 25.4);
/// The pointer's width, and how far it reaches from the centre.
const SELECTOR_POINTER: (f32, f32) = (5.6, 39.8);
/// The straight segments of the arc behind the pointer.
const GRIP_ARC_STEPS: usize = 16;
/// The ticks, one per effect: the angle of the two nearest 12 o'clock, the
/// pitch between them, their inner and outer radii, the outer radius of the
/// two at the top, and their width.
const SELECTOR_TICK_FIRST: f32 = 11.2;
const SELECTOR_TICK_PITCH: f32 = 22.48;
const SELECTOR_TICK_INNER: f32 = 37.9;
const SELECTOR_TICK_OUTER: f32 = 55.4;
const SELECTOR_TICK_TOP_OUTER: f32 = 61.9;
const SELECTOR_TICK_WIDTH: f32 = 1.8;
/// The ticks on each side of 12 o'clock.
const SELECTOR_TICKS_PER_SIDE: usize = 7;
/// The tick the pointer rests on: DELAY's, the last on the left.
const SELECTOR_POINTER_TICK: f32 =
    -(SELECTOR_TICK_FIRST + SELECTOR_TICK_PITCH * (SELECTOR_TICKS_PER_SIDE - 1) as f32);

/// The BEAT FX effect selector, as the DJM-A9 draws its selectors: a dark disc
/// in a silver ring, a silver inner ring, two white grip lines along the
/// pointer, a white arc behind them, and a white pointer. A printed tick marks
/// each effect, and the one under the pointer is white.
pub(super) fn collect_selector(list: &mut ShapeList, layout: &UiScale, spot: Spot) {
    let centre = pt(layout, spot.x, spot.y);
    for k in 0..SELECTOR_TICKS_PER_SIDE {
        let outer = if k == 0 {
            SELECTOR_TICK_TOP_OUTER
        } else {
            SELECTOR_TICK_OUTER
        };
        for side in [-1.0f32, 1.0] {
            let deg = side * (SELECTOR_TICK_FIRST + SELECTOR_TICK_PITCH * k as f32);
            let colour = if (deg - SELECTOR_POINTER_TICK).abs() < 0.1 {
                COL_WHITE
            } else {
                PRINT
            };
            let d = compass_unit(deg);
            list.line_segment(
                [
                    centre + d * len(layout, SELECTOR_TICK_INNER),
                    centre + d * len(layout, outer),
                ],
                stroke(layout, SELECTOR_TICK_WIDTH, colour),
            );
        }
    }

    let fine = stroke(layout, FINE, COL_SILVER);
    list.circle_filled(centre, len(layout, SELECTOR_DISC), COL_BTN);
    list.circle_stroke(centre, len(layout, SELECTOR_RING), fine);
    let inner = len(layout, SELECTOR_INNER_RING);
    list.circle_stroke(centre, inner, fine);

    let forward = compass_unit(SELECTOR_POINTER_TICK);
    let across = Vec2::new(-forward.y, forward.x);
    let (offset, end) = SELECTOR_GRIPS;
    let (offset, end) = (len(layout, offset), len(layout, end));
    let half = (end * end - offset * offset).max(0.0).sqrt();
    let grip = Stroke::new(fine.width, COL_WHITE);
    for side in [-1.0f32, 1.0] {
        let foot = centre + across * offset * side;
        list.line_segment([foot - forward * half, foot + forward * half], grip);
    }
    // The arc behind the pointer joins the grip lines' back ends.
    let back = |side: f32| {
        let p = centre + across * offset * side - forward * half;
        (p.y - centre.y).atan2(p.x - centre.x)
    };
    let from = back(1.0);
    let mut sweep = back(-1.0) - from;
    while sweep > std::f32::consts::PI {
        sweep -= std::f32::consts::TAU;
    }
    while sweep <= -std::f32::consts::PI {
        sweep += std::f32::consts::TAU;
    }
    let arc: Vec<Pos2> = (0..=GRIP_ARC_STEPS)
        .map(|i| centre + Vec2::angled(from + sweep * i as f32 / GRIP_ARC_STEPS as f32) * end)
        .collect();
    list.add(Shape::line(arc, grip));

    let (width, reach) = SELECTOR_POINTER;
    list.line_segment(
        [centre, centre + forward * len(layout, reach)],
        stroke(layout, width, COL_WHITE),
    );
}

/// The DJM-A9's X-PAD strip, in DJM-A9 reference units, which match drawing
/// units to within 2%: the outline's width and rounding, and the radius of a
/// beat lamp.
const X_PAD_LINE: f32 = 2.0;
const X_PAD_ROUNDING: f32 = 4.0;
const X_PAD_LAMP_R: f32 = 1.0;

/// The X-PAD strip as the DJM-A9 draws it: a silver outline with a row of
/// unlit beat lamps along its top, six groups of nine.
pub(super) fn collect_x_pad(list: &mut ShapeList, layout: &UiScale) {
    let outline = rect(layout, layout::X_PAD, 0.0).shrink(len(layout, X_PAD_LINE * 0.5));
    list.rect_stroke(
        outline,
        len(layout, X_PAD_ROUNDING),
        stroke(layout, X_PAD_LINE, COL_SILVER),
    );
    let r = len(layout, X_PAD_LAMP_R).max(1.0);
    for group in 0..layout::X_PAD_GROUP_COUNT {
        for lamp in 0..layout::X_PAD_GROUP_LAMPS {
            let x = layout::X_PAD_GROUPS.at(group) + layout::X_PAD_LAMP_PITCH * lamp as f32;
            list.circle_filled(pt(layout, x, layout::X_PAD_LAMP_Y), r, COL_DARK);
        }
    }
}

/// The border of the DJM-A9's outlined keys, in DJM-A9 reference units: the
/// stroke on the key's edge, the gap outside it, and the outer stroke.
const OUTLINED_INNER: f32 = 3.0;
const OUTLINED_GAP: f32 = 2.0;
const OUTLINED_OUTER: f32 = 2.0;
/// The rounding of an outlined key's edge, as a share of its height.
const OUTLINED_ROUNDING: f32 = 0.075;

/// An outlined key's body in `fill` and its double silver border, whose
/// outer edge lies on `outline`. Returns the body.
fn collect_outlined_body(
    list: &mut ShapeList,
    layout: &UiScale,
    outline: Rect,
    fill: Color32,
) -> Rect {
    let reach = OUTLINED_INNER * 0.5 + OUTLINED_GAP + OUTLINED_OUTER;
    let key = outline.shrink(len(layout, reach));
    let rounding = key.height() * OUTLINED_ROUNDING;
    list.rect_filled(key, rounding, fill);
    list.rect_stroke(key, rounding, stroke(layout, OUTLINED_INNER, COL_SILVER));
    let gap = len(
        layout,
        (OUTLINED_INNER + OUTLINED_OUTER) * 0.5 + OUTLINED_GAP,
    );
    list.rect_stroke(
        key.expand(gap),
        rounding + gap,
        stroke(layout, OUTLINED_OUTER, COL_SILVER),
    );
    key
}

/// A key drawn as the DJM-A9 draws an unlit outlined key, such as CUE or
/// CH SELECT: a dark body in a double silver border, with a silver legend
/// `cap` drawing units tall. The border's outer edge lies on the spot's
/// outline.
pub(super) fn collect_outlined_key(
    list: &mut ShapeList,
    ctx: &egui::Context,
    layout: &UiScale,
    spot: Spot,
    dx: f32,
    legend: &str,
    cap: f32,
) {
    let key = collect_outlined_body(list, layout, rect(layout, spot, dx), COL_BTN);
    collect_legend(
        list,
        ctx,
        key.center(),
        legend,
        len(layout, cap) / DIGIT_HEIGHT,
        COL_SILVER,
    );
}

/// The MIXER SETTINGS gear, in drawing units: the radius of its body and of
/// the hole in it, its teeth, and each tooth's half-width at the body and at
/// the tip, with the tip's radius.
const COG_BODY: f32 = 6.85;
const COG_HOLE: f32 = 3.9;
const COG_TEETH: usize = 8;
const COG_TOOTH_BASE: f32 = 1.68;
const COG_TOOTH_TIP: f32 = 1.22;
const COG_TOOTH_TIP_R: f32 = 10.41;
/// How far a tooth's base reaches inside the body.
const COG_TOOTH_OVERLAP: f32 = 0.5;

/// The MIXER SETTINGS gear at `centre` in `colour`, its hole showing
/// `face`.
pub(super) fn collect_cog(
    list: &mut ShapeList,
    layout: &UiScale,
    centre: Pos2,
    colour: Color32,
    face: Color32,
) {
    list.circle_filled(centre, len(layout, COG_BODY), colour);
    let (base, tip, tip_r) = (COG_TOOTH_BASE, COG_TOOTH_TIP, COG_TOOTH_TIP_R);
    // The tooth's base starts inside the body so that no seam shows.
    let base_r = COG_BODY - COG_TOOTH_OVERLAP;
    let pitch = 360.0 / COG_TEETH as f32;
    for i in 0..COG_TEETH {
        let along = compass_unit(pitch * i as f32);
        let across = Vec2::new(-along.y, along.x);
        let at = |r: f32, half: f32| centre + along * len(layout, r) + across * len(layout, half);
        list.add(Shape::convex_polygon(
            vec![
                at(base_r, -base),
                at(tip_r, -tip),
                at(tip_r, tip),
                at(base_r, base),
            ],
            colour,
            Stroke::NONE,
        ));
    }
    list.circle_filled(centre, len(layout, COG_HOLE), face);
}
