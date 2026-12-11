//! The XDJ-AZ's middle and top: the screen and its housing keys, the browse
//! pod, LOAD 1-4, the mixer, BEAT FX, and the MIC and MASTER panels. The
//! housing keys, the pod, LOAD 1-4, MIXER SETTINGS, QUANTIZE and the USB STOP
//! keys press the unit's buttons; the rest is drawn. The housing keys and the
//! pod are the CDJ-3000X's, and take that slate's styles. The mixer's knobs,
//! faders and meters take the DJM-A9 slate's style (see [`mixer_parts`]).

use cdj3k_emu_panel::mosi_frame::StepLed;
use cdj3k_emu_panel::{Btn, Lamp};
use egui::{Color32, FontFamily, FontId, Rect, Vec2};

use super::keys::{
    collect_rect, collect_round, RectKey, CALL_KEY, JUMP_KEY, LAMP_DOT, LAMP_KEY, LOOP_KEY, NAV_KEY,
};
use super::layout::{self, Spot};
use super::legends;
use super::mixer_parts::{
    self, collect_knob, COLOR_KNOB, EQ_KNOB, LARGE_LEVEL_KNOB, LEVEL_KNOB, TIME_KNOB, TRIM_KNOB,
};
use super::paint::{
    self, bold_family, collect_legends, collect_marks, collect_tag, len, pt, rect, stroke,
    DIGIT_HEIGHT, LINE, PRINT,
};
use super::{lamp_tint, pod, usb};
use crate::app::buttons::color_to_u32;
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::{
    draw_lcd, ButtonType, UiScale, COL_BLACK, COL_BLUE, COL_BTN, COL_BTN_TEXT, COL_BTN_WHITE,
    COL_DARK, COL_RED, COL_SILVER,
};
use crate::app::CdjApp;

/// How far the shared LCD insets the screen from the bezel it is given, in
/// reference units.
const LCD_BEZEL: f32 = 4.0;
/// The veil over the controls that do nothing.
const DRAWN_ONLY_VEIL: Color32 = Color32::from_black_alpha(165);

/// The keys above the screen, each with its lamp and the colour its legend
/// lights in.
const TOP_ROW: [(&str, Btn, Lamp, Color32); 6] = [
    ("SOURCE", Btn::Source, Lamp::Source, COL_BTN_WHITE),
    ("BROWSE", Btn::Browse, Lamp::Browse, COL_BLUE),
    ("TAG LIST", Btn::TagList, Lamp::TagList, COL_BLUE),
    ("PLAYLIST", Btn::Playlist, Lamp::Playlist, COL_BLUE),
    ("SEARCH", Btn::SearchMenu, Lamp::Search, COL_BLUE),
    ("MENU", Btn::Menu, Lamp::Menu, COL_BTN_WHITE),
];

/// LOAD 1-4: each key's button, lamp and lamp colour. LOAD 1 and 2 light
/// blue, LOAD 3 and 4 white.
const LOAD_KEYS: [(Btn, Lamp, Color32); 4] = [
    (Btn::Load1, Lamp::Load1, COL_BLUE),
    (Btn::Load2, Lamp::Load2, COL_BLUE),
    (Btn::Load3, Lamp::Load3, COL_BTN_WHITE),
    (Btn::Load4, Lamp::Load4, COL_BTN_WHITE),
];
/// LOAD 1-4, in drawing units: the key's rounding, the insets of the grey
/// band inside its rim and of the black face from the key's left, top, right
/// and bottom edges, the face's rounding, and the numeral's ink height.
const LOAD_ROUNDING: f32 = 2.3;
const LOAD_BAND: [f32; 4] = [3.1, 4.1, 3.0, 1.9];
const LOAD_FACE: [f32; 4] = [6.8, 7.0, 6.8, 3.6];
const LOAD_FACE_ROUNDING: f32 = 1.4;
const LOAD_NUMERAL: f32 = 11.4;
/// The rounding of the bars under LOAD 1-4, in drawing units.
const LOAD_BAR_ROUNDING: f32 = 1.0;
/// The ink height of the outlined keys' legends, in drawing units.
const CUE_LEGEND: f32 = 12.0;
const SOUND_COLOR_LEGEND: f32 = 8.8;
const FX_FREQUENCY_LEGEND: f32 = 11.0;
const CH_SELECT_LEGEND: [f32; 2] = [11.4, 9.8];

/// Where a knob that sets a level points: at its lowest setting.
const LEVEL_POINTER: f32 = -150.0;

const SOUND_COLOR_FX: [&str; 6] = ["SPACE", "DUB\nECHO", "CRUSH", "SWEEP", "NOISE", "FILTER"];
const CH_SELECT: [&str; 8] = ["3", "1", "2", "4", "MIC", "CF. A", "CF. B", "MST"];
const FX_FREQUENCY: [&str; 3] = ["LOW", "MID", "HI"];

pub(super) fn draw_mixer(app: &mut CdjApp, ui: &mut egui::Ui, p: &egui::Painter, layout: &UiScale) {
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    app.frame_shape_count += app.inputs.caches.top_statics.paint(p, layout, ppp, |list| {
        collect_statics(list, &ctx, layout);
    });
    // Darken the controls that do nothing; the working keys inside these
    // areas are drawn after the veil.
    for spot in layout::DRAWN_ONLY {
        let r = rect(layout, spot, 0.0);
        p.rect_filled(r, 0.0, DRAWN_ONLY_VEIL);
    }

    let bezel = layout::LCD.rect().expand(LCD_BEZEL);
    if cdj3k_emu_platform::menu_state::lock().screen_extended {
        let picture = layout::LCD_EXTENDED.rect();
        draw_lcd::draw_main_lcd_over_bezel(app, ui, p, layout, bezel, picture);
    } else {
        draw_lcd::draw_main_lcd(app, ui, p, layout, bezel);
    }

    for ((legend, btn, lamp, lit), spot) in TOP_ROW.into_iter().zip(layout::TOP_ROW) {
        let text = browse_legend(app.mosi().step(lamp), lit);
        draw_unit_key(
            app,
            ui,
            layout,
            RectKey { text, ..NAV_KEY },
            spot,
            legend,
            bold_family(),
            legend,
            btn,
        );
    }
    for (i, (spot, key)) in layout::LOAD.into_iter().zip(LOAD_KEYS).enumerate() {
        draw_load_key(app, ui, layout, spot, i, key);
    }
    let settings = rect(layout, layout::MIXER_SETTINGS, 0.0);
    app.shape_btn(
        ui,
        settings,
        0,
        "mixer_settings",
        Some(Btn::MixerSettings),
        |list, pressed| {
            let rounding = len(layout, LOAD_FACE_ROUNDING);
            let face = if pressed { COL_DARK } else { COL_BLACK };
            list.rect_filled(settings, rounding, face);
            list.rect_stroke(settings, rounding, stroke(layout, paint::FINE, LINE));
            mixer_parts::collect_cog(list, layout, settings.center(), PRINT, face);
        },
    );
    pod::draw_pod(app, ui, p, layout);
    draw_quantize(app, ui, layout);
    usb::draw_usb_controls(app, ui, p, layout);
}

/// QUANTIZE, whose lamp is the dot on its face.
fn draw_quantize(app: &mut CdjApp, ui: &mut egui::Ui, layout: &UiScale) {
    let quantize = LAMP_KEY.place(layout, layout::QUANTIZE, 0.0);
    let dot = lamp_tint(app.mosi().lamp(Lamp::Quantize), COL_RED).unwrap_or(COL_BTN_TEXT);
    app.circle_btn(
        ui,
        layout,
        quantize.centre,
        quantize.radius,
        Some(COL_BLACK),
        None,
        LAMP_DOT,
        Some(dot),
        None,
        quantize.font,
        None,
        Some(quantize.border),
        "quantize",
        Btn::Quantize,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_unit_key(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    layout: &UiScale,
    style: RectKey,
    spot: Spot,
    legend: &str,
    family: FontFamily,
    id: impl std::hash::Hash + std::fmt::Debug,
    btn: Btn,
) {
    let key = style.place(layout, spot, 0.0);
    app.btn(
        ui,
        layout,
        ButtonType::Basic,
        key.rect,
        legend,
        key.font,
        Some(style.text),
        style.fill,
        None,
        None,
        None,
        Some(key.border),
        family,
        id,
        btn,
    );
}

/// The share of its lit colour that a dim legend above the screen shows.
const DIM_LEGEND: f32 = 0.7;

/// The legend colour of a key above the screen, as the CDJ-3000 lights it:
/// `lit` when on, [`DIM_LEGEND`] of `lit` when dim, and grey when off.
fn browse_legend(step: StepLed, lit: Color32) -> Color32 {
    let dim = |v: u8| (f32::from(v) * DIM_LEGEND) as u8;
    match step {
        StepLed::Full => lit,
        StepLed::Medium => Color32::from_rgb(dim(lit.r()), dim(lit.g()), dim(lit.b())),
        StepLed::Off => COL_BTN_TEXT,
    }
}

/// A LOAD key: a silver rim, a band that shows the lamp, and a black face
/// with the deck number, which the lamp colours too.
fn draw_load_key(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    layout: &UiScale,
    spot: Spot,
    i: usize,
    (btn, lamp, colour): (Btn, Lamp, Color32),
) {
    let r = rect(layout, spot, 0.0);
    let inset = |[left, top, right, bottom]: [f32; 4]| {
        Rect::from_min_max(
            r.min + Vec2::new(len(layout, left), len(layout, top)),
            r.max - Vec2::new(len(layout, right), len(layout, bottom)),
        )
    };
    let ctx = ui.ctx().clone();
    let lit = lamp_tint(app.mosi().lamp(lamp), colour);
    let state = lit.map_or(0, color_to_u32);
    app.shape_btn(ui, r, state, ("load", i), Some(btn), |list, pressed| {
        let rounding = len(layout, LOAD_ROUNDING);
        list.rect_filled(r, rounding, COL_SILVER);
        list.rect_filled(inset(LOAD_BAND), rounding, lit.unwrap_or(COL_BTN));
        let face = inset(LOAD_FACE);
        let face_rounding = len(layout, LOAD_FACE_ROUNDING);
        list.rect_filled(
            face,
            face_rounding,
            if pressed { COL_DARK } else { COL_BLACK },
        );
        list.rect_stroke(face, face_rounding, stroke(layout, paint::FINE, LINE));
        list.text_centered_ink(
            &ctx,
            face.center(),
            ["1", "2", "3", "4"][i],
            FontId::new(len(layout, LOAD_NUMERAL) / DIGIT_HEIGHT, bold_family()),
            lit.unwrap_or(PRINT),
        );
    });
}

/// Collects the drawn controls and the legends, which change only on a
/// resize.
fn collect_statics(list: &mut ShapeList, ctx: &egui::Context, layout: &UiScale) {
    pod::collect_pod_outline(list, layout);
    for bar in layout::LOAD_BARS {
        let r = rect(layout, bar, 0.0);
        let rounding = len(layout, LOAD_BAR_ROUNDING);
        list.rect_filled(r, rounding, COL_BTN);
        list.rect_stroke(r, rounding, stroke(layout, paint::FINE, LINE));
    }
    collect_mic(list, ctx, layout);
    collect_master(list, ctx, layout);
    usb::collect_usb_signs(list, layout);
    collect_mixer_column(list, ctx, layout);
    for strip in 0..4 {
        collect_channel(list, ctx, layout, strip);
    }
    collect_crossfader(list, layout);
    collect_beat_fx(list, ctx, layout);
    collect_legends(list, ctx, layout, &legends::PANEL, 0.0);
    collect_legends(list, ctx, layout, &legends::FX_NAMES, 0.0);
    collect_marks(list, layout, &legends::PANEL_MARKS, 0.0);
}

/// The MIC panel: the ON keys, TALK OVER, each microphone's lamps and knobs,
/// and the WAKE UP box under QUANTIZE.
fn collect_mic(list: &mut ShapeList, ctx: &egui::Context, layout: &UiScale) {
    for spot in layout::MIC_ON {
        collect_round(list, ctx, layout, CALL_KEY, spot, 0.0, COL_BLACK, "ON");
    }
    collect_round(
        list,
        ctx,
        layout,
        LAMP_KEY,
        layout::TALK_OVER,
        0.0,
        COL_BLACK,
        LAMP_DOT,
    );
    for spot in layout::MIC_LEDS {
        list.circle_stroke(
            pt(layout, spot.x, spot.y),
            len(layout, spot.w * 0.5),
            stroke(layout, paint::FINE, PRINT),
        );
    }
    for knobs in layout::MIC_KNOBS {
        collect_knob(list, layout, knobs[0], &LEVEL_KNOB, LEVEL_POINTER);
        for knob in &knobs[1..] {
            collect_knob(list, layout, *knob, &EQ_KNOB, 0.0);
        }
    }
    collect_tag(list, ctx, layout, layout::WAKE_UP, 0.0, "WAKE UP", true);
}

/// The MASTER panel: the knobs, the CUE key, the level meter, and the USB
/// slots with their lamps.
fn collect_master(list: &mut ShapeList, ctx: &egui::Context, layout: &UiScale) {
    let [level, low, mid, hi, booth] = layout::MASTER_KNOBS;
    collect_knob(list, layout, level, &LEVEL_KNOB, LEVEL_POINTER);
    for knob in [low, mid, hi] {
        collect_knob(list, layout, knob, &EQ_KNOB, 0.0);
    }
    collect_knob(list, layout, booth, &LEVEL_KNOB, LEVEL_POINTER);
    mixer_parts::collect_outlined_key(
        list,
        ctx,
        layout,
        layout::MASTER_CUE,
        0.0,
        "CUE",
        CUE_LEGEND,
    );

    mixer_parts::collect_meter_well(
        list,
        layout,
        rect(layout, layout::MASTER_METER, 0.0),
        layout::MASTER_METER_ROUNDING,
    );
    collect_legends(list, ctx, layout, &legends::MASTER_SCALE, 0.0);
    let [w, h] = layout::MASTER_METER_CELL;
    for i in 0..layout::MASTER_METER_CELL_COUNT {
        let x = layout::MASTER_METER_CELL_X.at(i);
        for y in layout::MASTER_METER_ROWS {
            let cell =
                Rect::from_center_size(pt(layout, x, y), Vec2::new(len(layout, w), len(layout, h)));
            mixer_parts::collect_meter_cell(list, layout, cell);
        }
    }

    usb::collect_usb_slots(list, layout);
}

/// The mixer's left column: SOUND COLOR FX, PARAMETER, and the headphone
/// controls.
fn collect_mixer_column(list: &mut ShapeList, ctx: &egui::Context, layout: &UiScale) {
    for (spot, legend) in layout::SOUND_COLOR_KEYS.into_iter().zip(SOUND_COLOR_FX) {
        mixer_parts::collect_outlined_key(list, ctx, layout, spot, 0.0, legend, SOUND_COLOR_LEGEND);
    }
    collect_knob(list, layout, layout::PARAMETER, &EQ_KNOB, 0.0);
    mixer_parts::collect_outlined_key(
        list,
        ctx,
        layout,
        layout::LINK_CUE,
        0.0,
        "LINK\nCUE",
        SOUND_COLOR_LEGEND,
    );
    collect_knob(list, layout, layout::HEADPHONES_MIX, &EQ_KNOB, 0.0);
    collect_knob(
        list,
        layout,
        layout::HEADPHONES_LEVEL,
        &LARGE_LEVEL_KNOB,
        LEVEL_POINTER,
    );
}

/// Channel strip `strip`, counted from the left: its knobs, its level meter,
/// COLOR, CUE, its number, its fader, and its legends.
fn collect_channel(list: &mut ShapeList, ctx: &egui::Context, layout: &UiScale, strip: usize) {
    let dx = strip as f32 * layout::CHANNEL_PITCH;
    let at = |s: Spot| Spot::new(s.x + dx, s.y, s.w, s.h);
    let [trim, hi, mid, low] = layout::CHANNEL_KNOBS;
    collect_knob(list, layout, at(trim), &TRIM_KNOB, LEVEL_POINTER);
    for knob in [hi, mid, low] {
        collect_knob(list, layout, at(knob), &EQ_KNOB, 0.0);
    }

    collect_channel_meter(list, layout, dx);

    let colour = at(layout::CHANNEL_COLOR);
    mixer_parts::collect_color_arcs(list, layout, colour);
    collect_knob(list, layout, colour, &COLOR_KNOB, 0.0);

    mixer_parts::collect_outlined_key(
        list,
        ctx,
        layout,
        layout::CHANNEL_CUE,
        dx,
        "CUE",
        CUE_LEGEND,
    );
    let (number_y, number_h) = layout::CHANNEL_NUMBER;
    list.text_centered_ink(
        ctx,
        pt(layout, layout::CHANNEL_X[0] + dx, number_y),
        layout::CHANNEL_NUMBERS[strip],
        FontId::new(len(layout, number_h) / DIGIT_HEIGHT, bold_family()),
        PRINT,
    );

    collect_fader_scale(list, layout, dx);
    mixer_parts::collect_rail(list, rect(layout, at(layout::CHANNEL_FADER_SLOT), 0.0));
    let (band_w, band_h) = layout::CHANNEL_FADER_BAND;
    mixer_parts::collect_fader_head(
        list,
        layout,
        rect(layout, at(layout::CHANNEL_FADER_CAP), 0.0),
        Vec2::new(band_w, band_h),
    );

    collect_legends(list, ctx, layout, &legends::CHANNEL, dx);
    // The last strip has the column's edge on its right instead of a scale.
    if strip < 3 {
        collect_legends(list, ctx, layout, &legends::FADER_SCALE, dx);
    }
}

/// A channel's level meter, `dx` drawing units right of the first: its well
/// and its unlit segments.
fn collect_channel_meter(list: &mut ShapeList, layout: &UiScale, dx: f32) {
    mixer_parts::collect_meter_well(
        list,
        layout,
        rect(layout, layout::METER_FRAME, dx),
        layout::METER_FRAME_ROUNDING,
    );
    let x = layout::CHANNEL_X[0] + dx + layout::METER_DX;
    let (seg_w, seg_h) = layout::METER_SEGMENT;
    let [first, last] = layout::METER_Y;
    let n = layout::METER_SEGMENTS;
    for i in 0..n {
        let top = first + (last - first) * i as f32 / (n - 1) as f32;
        let cell = paint::ink_rect(
            layout,
            [x - seg_w * 0.5, top, x + seg_w * 0.5, top + seg_h],
            0.0,
        );
        mixer_parts::collect_meter_cell(list, layout, cell);
    }
}

/// A channel fader's scale, `dx` drawing units right of the first. The ticks
/// stop at the rail on either side, and the end ticks are wider.
fn collect_fader_scale(list: &mut ShapeList, layout: &UiScale, dx: f32) {
    let cx = layout::CHANNEL_X[0] + dx;
    let [gap, reach] = layout::FADER_TICK_SPAN;
    let (thin, wide) = layout::FADER_TICK_WIDTHS;
    let last = layout::FADER_TICK_COUNT - 1;
    for i in 0..=last {
        let y = layout::FADER_TICK_Y.at(i);
        let width = if i == 0 || i == last { wide } else { thin };
        for [from, to] in [[cx - reach, cx - gap], [cx + gap, cx + reach]] {
            list.line_segment(
                [pt(layout, from, y), pt(layout, to, y)],
                stroke(layout, width, PRINT),
            );
        }
    }
}

/// The crossfader: its ticks, its rail and its cap at the A end.
fn collect_crossfader(list: &mut ShapeList, layout: &UiScale) {
    let (thin, wide) = layout::CROSSFADER_TICK_WIDTHS;
    let centre = (layout::CROSSFADER_TICK_COUNT - 1) / 2;
    for i in 0..layout::CROSSFADER_TICK_COUNT {
        let x = layout::CROSSFADER_TICK_X.at(i);
        let width = if i % centre == 0 { wide } else { thin };
        for [top, bottom] in layout::CROSSFADER_TICK_HALVES {
            list.line_segment(
                [pt(layout, x, top), pt(layout, x, bottom)],
                stroke(layout, width, PRINT),
            );
        }
    }
    mixer_parts::collect_rail(list, rect(layout, layout::CROSSFADER_SLOT, 0.0));
    let (band_w, band_h) = layout::CROSSFADER_BAND;
    mixer_parts::collect_fader_head(
        list,
        layout,
        rect(layout, layout::CROSSFADER_CAP, 0.0),
        Vec2::new(band_w, band_h),
    );
}

/// BEAT FX and X-PAD: the strip, the keys, the effect selector and the
/// knobs.
fn collect_beat_fx(list: &mut ShapeList, ctx: &egui::Context, layout: &UiScale) {
    mixer_parts::collect_x_pad(list, layout);

    for (spot, legend) in [(layout::BEAT_PREV, "◀"), (layout::BEAT_NEXT, "▶")] {
        collect_rect(list, ctx, layout, JUMP_KEY, spot, 0.0, legend);
    }
    for spot in [layout::AUTO_TAP, layout::FX_QUANTIZE] {
        collect_round(list, ctx, layout, LAMP_KEY, spot, 0.0, COL_BLACK, LAMP_DOT);
    }
    collect_round(
        list,
        ctx,
        layout,
        CALL_KEY,
        layout::TAP,
        0.0,
        COL_BLACK,
        "TAP",
    );
    for (spot, legend) in layout::FX_FREQUENCY.into_iter().zip(FX_FREQUENCY) {
        mixer_parts::collect_outlined_key(
            list,
            ctx,
            layout,
            spot,
            0.0,
            legend,
            FX_FREQUENCY_LEGEND,
        );
    }
    // The channel numbers are taller than the words.
    for (i, (spot, legend)) in layout::CH_SELECT.into_iter().zip(CH_SELECT).enumerate() {
        let cap = CH_SELECT_LEGEND[i / 4];
        mixer_parts::collect_outlined_key(list, ctx, layout, spot, 0.0, legend, cap);
    }

    mixer_parts::collect_selector(list, layout, layout::FX_SELECT);
    collect_knob(list, layout, layout::FX_TIME, &TIME_KNOB, 0.0);
    collect_knob(list, layout, layout::FX_LEVEL, &EQ_KNOB, 0.0);

    // ON/OFF has a lamp ring, as IN/CUE has.
    collect_round(
        list,
        ctx,
        layout,
        LOOP_KEY,
        layout::FX_ON,
        0.0,
        COL_BLACK,
        "",
    );
}
