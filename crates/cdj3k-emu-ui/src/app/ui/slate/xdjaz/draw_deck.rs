//! One deck of the XDJ-AZ: its keys, its pads, its jog wheel and its tempo
//! fader. It draws inside [`CdjApp::with_deck`], so each control is the active
//! deck's. The right deck's controls are the left deck's moved right by
//! [`layout::DECK2_DX`]. The keys the XDJ-AZ shares with the CDJ-3000X take
//! that slate's styles from [`keys`].

use cdj3k_emu_panel::mosi_frame::{self, LampState, LedPart};
use cdj3k_emu_panel::Lamp;
use egui::epaint::CornerRadiusF32;
use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

use super::deck_keys::{
    Housed, Lit, Round, Square, DECK_SELECT, DECK_SELECT_FACE, DECK_SELECT_HALF_INSET,
    DECK_SELECT_HALF_ROUNDING, DECK_SELECT_KEY_ROUNDING, DECK_SELECT_NUMERAL, HOUSED_FACE,
    HOUSED_KEY, HOUSED_KEYS, HOUSED_LEGEND, HOUSING_LINES, PADS, PAD_FACE, PAD_MODES, PAD_MODE_LED,
    PAD_MODE_RIM, PAD_MODE_ROUNDING, PAD_RIM_LINE, PAD_ROUNDING, RECT_KEYS, ROUND_KEYS,
    SHIFT_FRAME, SHIFT_KEY, SHIFT_KEY_LIP, SHIFT_LEGEND,
};
use super::keys::{self, collect_frame, collect_legend, collect_round_key, x3, HOT_CUE_KEY};
use super::lamp_tint;
use super::layout::{self, Spot};
use super::legends;
use super::paint::{
    self, bold_family, collect_legends, collect_marks, collect_tag, hline, legend_family, len, pt,
    rect, stroke, DIGIT_HEIGHT, LINE, PRINT, RULE,
};
use crate::app::buttons::color_to_u32;
use crate::app::ui::condensed_family;
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::key_dims::TEMPO_RESET_LED_STROKE;
use crate::app::ui::{
    collect_back_double_circle_border, collect_bordered_rect_section, ButtonType, DoubleBorderSpec,
    JogChrome, StrokeSpec, UiScale, COL_BLACK, COL_BTN, COL_BTN_HOT, COL_BTN_TEXT, COL_DARK,
    COL_GREEN, COL_SILVER, COL_WHITE,
};
use crate::app::CdjApp;

/// The jog assembly prints JOG FEEL with its knob, as on the CDJ-3000X.
const JOG_CHROME: JogChrome = JogChrome {
    adjust_label: "JOG FEEL",
    nav_arrows: false,
};

/// The tempo fader, in CDJ-3000X reference units: the backdrop's rounding and
/// strokes, and the two track bars' width and spacing.
const TEMPO_BACKDROP_ROUNDING: f32 = 36.0;
const TEMPO_BACKDROP_INNER: f32 = 5.0;
const TEMPO_BACKDROP_OUTER: f32 = 3.0;
const TEMPO_BAR_W: f32 = 5.0;
const TEMPO_BAR_GAP: f32 = 12.0;
/// The line across the cap spans this share of the backdrop's inner width.
const TEMPO_CAP_LINE_SPAN: f32 = 0.8;
/// The radius of the scale's dots, in CDJ-3000X reference units.
const TEMPO_DOT_R: f32 = 2.0;
/// The scale leaves out the dots within this many drawing units of its
/// centre, where the 0 is printed.
const TEMPO_ZERO_GAP: f32 = 20.0;
/// The rounding of the boxes printed round the pad mode SHIFT legends and
/// round DELETE, and DELETE's box's padding round its legend, in drawing
/// units.
const BOX_ROUNDING: f32 = 2.0;
const DELETE_BOX_PAD: f32 = 4.0;
/// The outline of the capsule under TRACK SEARCH and SEARCH, in CDJ-3000X
/// reference units.
const SEARCH_FRAME_STROKE: f32 = 4.0;
/// The width of the line inside a pad's rim, in drawing units.
const PAD_RIM_LINE_W: f32 = 0.5;

/// Draws deck `deck`, which is the active deck.
pub(super) fn draw_deck(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    layout: &UiScale,
    deck: usize,
) {
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    app.frame_shape_count += app
        .inputs
        .caches
        .left_statics
        .paint(p, layout, ppp, |list| {
            collect_statics(list, &ctx, layout, deck);
        });

    for key in &ROUND_KEYS {
        draw_round_key(app, ui, layout, key, deck);
    }
    for key in &RECT_KEYS {
        draw_rect_key(app, ui, layout, key, deck);
    }
    for key in &HOUSED_KEYS {
        draw_housed_key(app, ui, layout, key, deck);
    }
    draw_deck_select(app, ui, layout, deck);
    draw_pad_modes(app, ui, layout, deck);
    draw_pads(app, ui, layout, deck);
    app.draw_jog_wheel_section(ui, p, layout, layout::JOG.on_deck(deck).rect(), JOG_CHROME);
    draw_tempo_fader(app, ui, p, layout, deck);
    draw_tempo_reset_lamp(app, p, layout, deck);
}

/// The lamp between TEMPO RESET and the fader's 0 mark, lit green while the
/// tempo is at 0, drawn as the CDJ-3000X draws it.
fn draw_tempo_reset_lamp(app: &CdjApp, p: &egui::Painter, layout: &UiScale, deck: usize) {
    let led = rect(layout, layout::TEMPO_LED, deck as f32 * layout::DECK2_DX);
    let colour = lit_colour(app, Lamp::TempoReset, COL_GREEN).unwrap_or(COL_SILVER);
    p.line_segment(
        [led.left_center(), led.right_center()],
        Stroke::new(x3(layout, TEMPO_RESET_LED_STROKE), colour),
    );
}

/// Collects the deck's legends, frames and scales, which change only on a
/// resize.
fn collect_statics(list: &mut ShapeList, ctx: &egui::Context, layout: &UiScale, deck: usize) {
    let dx = deck as f32 * layout::DECK2_DX;
    collect_legends(list, ctx, layout, &legends::DECK, dx);
    collect_legends(list, ctx, layout, &legends::DECK_BOXED, dx);
    collect_marks(list, layout, &legends::DECK_MARKS, dx);
    for (spot, text, filled) in layout::DECK_TAGS {
        collect_tag(list, ctx, layout, spot, dx, text, filled);
    }
    let fine = stroke(layout, paint::FINE, PRINT);
    for spot in layout::PAD_MODES_SHIFT {
        list.rect_stroke(rect(layout, spot, dx), len(layout, BOX_ROUNDING), fine);
    }
    let delete = legends::DECK_BOXED[4].ink;
    list.rect_stroke(
        paint::ink_rect(layout, delete, dx).expand(len(layout, DELETE_BOX_PAD)),
        len(layout, BOX_ROUNDING),
        fine,
    );
    for [x0, x1] in layout::TOP_ROW_LINKS {
        hline(list, layout, layout::LOOP_IN.y, [x0 + dx, x1 + dx], RULE);
    }
    for rule in [layout::PAD_MODE_RULE, layout::HOT_CUE_RULE] {
        for [x0, x1] in rule.halves {
            hline(list, layout, rule.y, [x0 + dx, x1 + dx], paint::HEAVY_RULE);
        }
    }

    // TRACK SEARCH and SEARCH sit on a capsule each.
    for (frame, keys) in layout::SEARCH_FRAMES.into_iter().zip([
        [layout::TRACK_PREV, layout::TRACK_NEXT],
        [layout::SEARCH_PREV, layout::SEARCH_NEXT],
    ]) {
        collect_back_double_circle_border(
            list,
            pt(layout, keys[0].x + dx, keys[0].y),
            pt(layout, keys[1].x + dx, keys[1].y),
            len(layout, frame.h * 0.5),
            x3(layout, SEARCH_FRAME_STROKE),
            COL_DARK,
            COL_SILVER,
        );
    }
    collect_frame(list, layout, rect(layout, layout::INST_DOUBLES, dx));
    let fine_line = stroke(layout, paint::FINE, LINE);
    for key in &HOUSED_KEYS {
        let outline = rect(layout, key.spot, dx);
        for line in HOUSING_LINES {
            list.rect_stroke(
                outline.shrink(len(layout, line.inset)),
                len(layout, line.rounding),
                fine_line,
            );
        }
    }
    collect_deck_select(list, layout, dx);

    collect_tempo_frame(list, layout, dx);
}

/// The tempo fader's backdrop, its track bars and the dotted scale.
fn collect_tempo_frame(list: &mut ShapeList, layout: &UiScale, dx: f32) {
    collect_bordered_rect_section(
        list,
        rect(layout, layout::TEMPO_FRAME, dx),
        Some(x3(layout, TEMPO_BACKDROP_ROUNDING)),
        Some(COL_BLACK),
        DoubleBorderSpec::from_strokes_with_gap(
            StrokeSpec {
                width: x3(layout, TEMPO_BACKDROP_INNER),
                color: COL_SILVER,
            },
            StrokeSpec {
                width: x3(layout, TEMPO_BACKDROP_OUTER),
                color: COL_DARK,
            },
            0.0,
        ),
    );
    let slot = rect(layout, layout::TEMPO_SLOT, dx);
    let half_gap = x3(layout, TEMPO_BAR_GAP) * 0.5;
    for x in [slot.center().x - half_gap, slot.center().x + half_gap] {
        list.line_segment(
            [Pos2::new(x, slot.top()), Pos2::new(x, slot.bottom())],
            Stroke::new(x3(layout, TEMPO_BAR_W), COL_SILVER),
        );
    }
    let [top, bottom] = layout::TEMPO_SCALE_Y;
    let centre = layout::TEMPO_FRAME.y;
    let dot = x3(layout, TEMPO_DOT_R);
    let n = layout::TEMPO_SCALE_DOTS;
    for i in 0..n {
        let y = top + (bottom - top) * i as f32 / (n - 1) as f32;
        // The 0 interrupts the scale at the centre.
        if (y - centre).abs() < TEMPO_ZERO_GAP {
            continue;
        }
        list.circle_filled(pt(layout, layout::TEMPO_SCALE_X + dx, y), dot, PRINT);
    }
}

/// DECK SELECT's frame and the outlines of each half of the frame.
fn collect_deck_select(list: &mut ShapeList, layout: &UiScale, dx: f32) {
    collect_frame(list, layout, rect(layout, layout::DECK_SELECT_FRAME, dx));
    let fine = stroke(layout, paint::FINE, LINE);
    for (side, half) in layout::DECK_SELECT_HALVES.into_iter().enumerate() {
        // Each half is rounded on its outer side only.
        let outer = |r: f32| {
            let r = len(layout, r);
            if side == 0 {
                CornerRadiusF32 {
                    nw: r,
                    sw: r,
                    ne: 0.0,
                    se: 0.0,
                }
            } else {
                CornerRadiusF32 {
                    nw: 0.0,
                    sw: 0.0,
                    ne: r,
                    se: r,
                }
            }
        };
        let outline = rect(layout, half, dx);
        let inner = outline.shrink(len(layout, DECK_SELECT_HALF_INSET));
        for (r, rounding) in [outline, inner].into_iter().zip(DECK_SELECT_HALF_ROUNDING) {
            list.add(Shape::rect_stroke(
                r,
                outer(rounding),
                fine,
                StrokeKind::Middle,
            ));
        }
    }
}

/// The DECK SELECT keys: each a key with its deck number on a black face. A
/// lit key shows its lamp colour round the face and on the number.
fn draw_deck_select(app: &mut CdjApp, ui: &mut egui::Ui, layout: &UiScale, deck: usize) {
    let dx = deck as f32 * layout::DECK2_DX;
    let ctx = ui.ctx().clone();
    let keys = layout::DECK_SELECT_KEYS.into_iter().zip(DECK_SELECT[deck]);
    for (side, (spot, key)) in keys.enumerate() {
        let body = rect(layout, spot, dx);
        let lit = lit_colour(app, key.lamp, key.colour);
        let id = ("deck_select", deck, side);
        app.shape_btn(
            ui,
            body,
            lit.map_or(0, color_to_u32),
            id,
            Some(key.btn),
            |list, pressed| {
                let fine = stroke(layout, paint::FINE, LINE);
                let rounding = len(layout, DECK_SELECT_KEY_ROUNDING);
                list.rect_filled(body, rounding, lit.unwrap_or(COL_BTN));
                list.rect_stroke(body, rounding, fine);
                let face = body.shrink(len(layout, DECK_SELECT_FACE.inset));
                let face_rounding = len(layout, DECK_SELECT_FACE.rounding);
                let fill = if pressed { COL_DARK } else { COL_BLACK };
                list.rect_filled(face, face_rounding, fill);
                list.rect_stroke(face, face_rounding, fine);
                list.text_centered_ink(
                    &ctx,
                    face.center(),
                    key.legend,
                    FontId::new(
                        len(layout, DECK_SELECT_NUMERAL) / DIGIT_HEIGHT,
                        bold_family(),
                    ),
                    lit.unwrap_or(PRINT),
                );
            },
        );
    }
}

/// The colour a level lamp of the active deck shows, or `None` while it is
/// off.
fn lit_colour(app: &CdjApp, lamp: Lamp, colour: Color32) -> Option<Color32> {
    lamp_tint(app.deck_lamp(lamp), colour)
}

fn draw_round_key(app: &mut CdjApp, ui: &mut egui::Ui, layout: &UiScale, key: &Round, deck: usize) {
    let mut style = key.style;
    let mut legend_colour = COL_BTN_TEXT;
    match key.lit {
        Some(Lit::Ring(lamp, colour)) => {
            if let Some(c) = lit_colour(app, lamp, colour) {
                style = style.with_inner(c);
            }
        }
        Some(Lit::Legend(lamp, colour)) => {
            legend_colour = lit_colour(app, lamp, colour).unwrap_or(COL_BTN_TEXT);
        }
        None => {}
    }
    let placed = style.place(layout, key.spot, deck as f32 * layout::DECK2_DX);
    let fill = key.fill.unwrap_or(COL_SILVER);
    let pressed_legend = key.pressed_legend.unwrap_or(legend_colour);
    let state = color_to_u32(legend_colour)
        ^ color_to_u32(fill).rotate_left(8)
        ^ color_to_u32(placed.border.inner.color).rotate_left(16);
    let ctx = ui.ctx().clone();
    let hit = Rect::from_center_size(placed.centre, Vec2::splat(placed.radius * 2.0));
    app.shape_btn(ui, hit, state, key.id, Some(key.btn), |list, pressed| {
        let (fill, legend) = if pressed {
            (COL_BTN_HOT, pressed_legend)
        } else {
            (fill, legend_colour)
        };
        collect_round_key(list, &ctx, &placed, fill, key.legend, placed.font, legend);
    });
}

fn draw_rect_key(app: &mut CdjApp, ui: &mut egui::Ui, layout: &UiScale, key: &Square, deck: usize) {
    let legend_colour = key
        .lit
        .and_then(|(lamp, colour)| lit_colour(app, lamp, colour))
        .unwrap_or(key.style.text);
    let placed = key
        .style
        .place(layout, key.spot, deck as f32 * layout::DECK2_DX);
    let family = if key.condensed {
        condensed_family()
    } else {
        legend_family(key.legend)
    };
    app.btn(
        ui,
        layout,
        ButtonType::Basic,
        placed.rect,
        key.legend,
        placed.font,
        Some(legend_colour),
        key.style.fill,
        None,
        None,
        (key.nudge != 0.0).then(|| Vec2::new(0.0, x3(layout, key.nudge))),
        Some(placed.border),
        family,
        key.id,
        key.btn,
    );
}

/// A key in its housing: a grey key with a black face and its legend, or
/// SHIFT's raised grey key with its framed legend.
fn draw_housed_key(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    layout: &UiScale,
    key: &Housed,
    deck: usize,
) {
    let legend_colour = key
        .lit
        .and_then(|(lamp, colour)| lit_colour(app, lamp, colour))
        .unwrap_or(PRINT);
    let outline = rect(layout, key.spot, deck as f32 * layout::DECK2_DX);
    let body = outline.shrink(len(layout, HOUSED_KEY.inset));
    let ctx = ui.ctx().clone();
    app.shape_btn(
        ui,
        body,
        color_to_u32(legend_colour),
        key.id,
        Some(key.btn),
        |list, pressed| {
            let face = outline.shrink(len(layout, HOUSED_FACE.inset));
            let cap = if key.framed {
                collect_shift_body(list, layout, body, face, pressed, legend_colour);
                SHIFT_LEGEND
            } else {
                collect_housed_body(list, layout, body, face, pressed);
                HOUSED_LEGEND
            };
            let family = if key.condensed {
                condensed_family()
            } else {
                legend_family(key.legend)
            };
            list.text(
                &ctx,
                face.center(),
                Align2::CENTER_CENTER,
                key.legend,
                FontId::new(len(layout, cap) / DIGIT_HEIGHT, family),
                legend_colour,
            );
        },
    );
}

/// A housed key's grey body and its black `face`.
fn collect_housed_body(
    list: &mut ShapeList,
    layout: &UiScale,
    body: Rect,
    face: Rect,
    pressed: bool,
) {
    let fill = if pressed { COL_BTN_HOT } else { COL_BTN };
    list.rect_filled(body, len(layout, HOUSED_KEY.rounding), fill);
    list.rect_filled(face, len(layout, HOUSED_FACE.rounding), COL_BLACK);
}

/// SHIFT's raised body with its lit top edge, and the frame round its
/// legend in `colour`.
fn collect_shift_body(
    list: &mut ShapeList,
    layout: &UiScale,
    body: Rect,
    face: Rect,
    pressed: bool,
    colour: Color32,
) {
    let rounding = len(layout, HOUSED_KEY.rounding);
    let fill = if pressed {
        SHIFT_KEY.down
    } else {
        SHIFT_KEY.up
    };
    list.rect_filled(body, rounding, fill);
    let lip = len(layout, SHIFT_KEY_LIP);
    list.line_segment(
        [
            Pos2::new(body.left() + rounding, body.top() + lip * 0.5),
            Pos2::new(body.right() - rounding, body.top() + lip * 0.5),
        ],
        Stroke::new(lip, SHIFT_KEY.edge),
    );
    let frame = SHIFT_FRAME;
    let r = Rect::from_center_size(
        face.center(),
        Vec2::new(
            len(layout, frame.w - frame.line),
            len(layout, frame.h - frame.line),
        ),
    );
    list.rect_stroke(
        r,
        len(layout, frame.rounding),
        stroke(layout, frame.line, colour),
    );
}

/// The colour an RGB lamp of the active deck shows through `part`, or `None`
/// while it is off.
fn rgb_colour(app: &CdjApp, lamp: Lamp, part: LedPart) -> Option<Color32> {
    match app.deck_lamp(lamp)? {
        LampState::Rgb(r, g, b) => app.mosi().led_color(part, r, g, b),
        _ => None,
    }
}

/// The colour a pad mode key of the active deck shows, or `None` while it is
/// off. The deck lights the selected mode at full drive and the others dim, and
/// a dim key fades toward grey as a dim pad does.
fn pad_mode_colour(app: &CdjApp, lamp: Lamp) -> Option<Color32> {
    match app.deck_lamp(lamp)? {
        LampState::Rgb(r, g, b) => {
            let level = mosi_frame::pad_level(r, g, b)?;
            let profile = app.mosi().led_profile(PAD_MODE_LED);
            mosi_frame::led_color_at(profile, r, g, b, level)
        }
        _ => None,
    }
}

/// The pad mode row: black keys whose outline is the lamp. A lit key's
/// outline and legend take the mode's colour.
fn draw_pad_modes(app: &mut CdjApp, ui: &mut egui::Ui, layout: &UiScale, deck: usize) {
    let dx = deck as f32 * layout::DECK2_DX;
    let ctx = ui.ctx().clone();
    for (i, mode) in PAD_MODES.into_iter().enumerate() {
        let lit = pad_mode_colour(app, mode.lamp);
        let rim = lit.unwrap_or(COL_SILVER);
        let legend_colour = lit.unwrap_or(HOT_CUE_KEY.text);
        let spot = layout::PAD_MODES[i];
        let font = HOT_CUE_KEY.place(layout, spot, dx).font;
        let r = rect(layout, spot, dx);
        app.shape_btn(
            ui,
            r,
            color_to_u32(rim),
            ("pad_mode", i),
            Some(mode.btn),
            |list, pressed| {
                let rounding = len(layout, PAD_MODE_ROUNDING);
                let face_fill = if pressed { COL_DARK } else { COL_BLACK };
                list.rect_filled(r, rounding, face_fill);
                let rim_w = len(layout, PAD_MODE_RIM);
                list.rect_stroke(r.shrink(rim_w * 0.5), rounding, Stroke::new(rim_w, rim));
                collect_legend(list, &ctx, r.center(), mode.legend, font, legend_colour);
            },
        );
    }
}

/// The eight pads in two rows of four, each rim lit in the colour the deck
/// sends.
fn draw_pads(app: &mut CdjApp, ui: &mut egui::Ui, layout: &UiScale, deck: usize) {
    let dx = deck as f32 * layout::DECK2_DX;
    for (i, btn) in PADS.into_iter().enumerate() {
        let spot = Spot::round(
            layout::PAD_COLUMNS[i % 4],
            layout::PAD_ROWS[i / 4],
            layout::PAD_SIZE,
        );
        let accent = rgb_colour(app, Lamp::HOT_CUES[i], LedPart::Pad).unwrap_or(COL_SILVER);
        let r = rect(layout, spot, dx);
        app.shape_btn(
            ui,
            r,
            color_to_u32(accent),
            ("pad", i),
            Some(btn),
            |list, pressed| {
                list.rect_filled(r, len(layout, PAD_ROUNDING), accent);
                list.rect_stroke(
                    r.shrink(len(layout, PAD_RIM_LINE.inset)),
                    len(layout, PAD_RIM_LINE.rounding),
                    stroke(layout, PAD_RIM_LINE_W, COL_DARK),
                );
                let face = Rect::from_center_size(r.center(), Vec2::splat(len(layout, PAD_FACE)));
                let face_fill = if pressed { COL_DARK } else { COL_BLACK };
                list.rect_filled(face, 0.0, face_fill);
            },
        );
    }
}

/// The top and bottom of the travel of the tempo cap's centre, on the screen.
fn tempo_travel(layout: &UiScale, deck: usize) -> (Pos2, Pos2) {
    let slot = layout::TEMPO_SLOT.on_deck(deck);
    let half = layout::TEMPO_TRAVEL * 0.5;
    (
        pt(layout, slot.x, slot.y - half),
        pt(layout, slot.x, slot.y + half),
    )
}

/// The tempo fader's cap, and the drag that moves it. The top of the travel is
/// 0 and the bottom 1, as `inputs.tempo` counts it.
fn draw_tempo_fader(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    layout: &UiScale,
    deck: usize,
) {
    let (top, bottom) = tempo_travel(layout, deck);
    let frame = rect(layout, layout::TEMPO_FRAME, deck as f32 * layout::DECK2_DX);
    app.drag_tempo(ui, frame, top.y, bottom.y - top.y);

    let size = layout::TEMPO_CAP;
    let centre = top.lerp(bottom, app.inputs.tempo);
    let cap = Rect::from_center_size(centre, Vec2::new(len(layout, size.w), len(layout, size.h)));
    let rounding = x3(layout, keys::CAP_ROUNDING);
    p.rect_filled(cap, rounding, COL_SILVER);
    p.rect_filled(
        Rect::from_center_size(
            centre,
            Vec2::new(cap.width(), cap.height() * keys::CAP_BAND),
        ),
        rounding * 0.5,
        COL_BTN,
    );
    let inner = frame.width() - 2.0 * x3(layout, TEMPO_BACKDROP_INNER);
    let half = inner * TEMPO_CAP_LINE_SPAN * 0.5;
    p.line_segment(
        [
            Pos2::new(centre.x - half, centre.y),
            Pos2::new(centre.x + half, centre.y),
        ],
        Stroke::new(x3(layout, keys::CAP_LINE), COL_WHITE),
    );
}
