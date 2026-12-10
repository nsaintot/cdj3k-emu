//! The USB slot stack at the head of the transport column.

use cdj3k_emu_panel::{mosi_frame, Btn, Lamp};
use egui::{Color32, FontFamily, Pos2, Rect, Stroke, Vec2};

use super::super::{ButtonType, CdjApp, UiScale, COL_BTN, COL_DARK, COL_SILVER};
use super::PERF_TRANSPORT_COL_REF;
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::{usb_casing, DoubleBorderSpec, StrokeSpec};

// ── USB 1 slot, at the top of the transport column ───────────────────────────
// The CDJ-3000X stacks the slot: the name, the rating, the casing, the light
// band, then a notch tab with "STOP" and a slim STOP button. USB 1 has a
// host-link computer glyph and no trident logo.
/// The centre line that the whole group shares.
pub(super) const PERF_U_USB_STOP_BTN: f32 = 0.331;
/// The button sits left of that centre line.
pub(super) const PERF_USB_STOP_BTN_OFF_X: f32 = -7.0;
/// V of each element within PERF_TRANSPORT_COL_REF.
pub(super) const PERF_V_USB_NAME: f32 = 0.014;
pub(super) const PERF_V_USB_RATING: f32 = 0.023;
pub(super) const PERF_V_USB_STOP_LABEL: f32 = 0.088;
pub(super) const PERF_V_USB_STOP_BTN: f32 = 0.098;

pub(super) const PERF_USB_NAME_FONT_SIZE: f32 = 36.0;
pub(super) const PERF_USB_RATING_FONT_SIZE: f32 = 24.0;
/// Drawn DC mark between "5 V" and "1 A": half-gap to the text, bar width,
/// stroke, and the half-separation of the solid bar from the broken one.
pub(super) const PERF_USB_DC_GAP: f32 = 21.0;
pub(super) const PERF_USB_DC_W: f32 = 20.0;
pub(super) const PERF_USB_DC_STROKE: f32 = 2.5;
pub(super) const PERF_USB_DC_SPLIT: f32 = 4.0;
pub(super) const PERF_USB_STOP_LABEL_FONT_SIZE: f32 = 30.0;

/// Placement of the dash drawn to the left of "STOP", which is
/// The notch tab is [`LEGEND_TAB_W`](super::super::LEGEND_TAB_W) wide.
pub(super) const PERF_USB_STOP_TAB_OFF_X: f32 = 54.0;
pub(super) const PERF_USB_STOP_LABEL_OFF_X: f32 = -34.0;

/// Host-link computer glyph, right of the USB 1 legend.
pub(super) const PERF_U_USB_LINK_GLYPH: f32 = 0.655;
pub(super) const PERF_V_USB_LINK_GLYPH: f32 = 0.021;
pub(super) const PERF_USB_LINK_GLYPH_W: f32 = 64.0;

/// STOP is a slim bar here, not the CDJ-3000's round eject button.
pub(super) const PERF_USB_STOP_BTN_W: f32 = 84.0;
pub(super) const PERF_USB_STOP_BTN_H: f32 = 20.0;
/// Border gap; the outer radius is this plus the corner rounding.
pub(super) const PERF_USB_STOP_BTN_ROUNDING: f32 = 1.0;
pub(super) const PERF_USB_STOP_BTN_INNER_STROKE: f32 = 1.5;
pub(super) const PERF_USB_STOP_BTN_OUTER_STROKE: f32 = 2.0;

/// Centre of the USB MOUNT casing.
pub(super) const PERF_U_USB_MOUNT: f32 = 0.331;
pub(super) const PERF_V_USB_MOUNT: f32 = 0.055;

/// Height of the light band, which sits flush on the cavity floor and spans its
/// full width.
pub(super) const PERF_USB_STRIP_H: f32 = 13.0;
/// USB 1's open tray: its offsets from the casing centre, its width, its
/// handle dome and its stroke.
pub(super) const PERF_USB_TRAY_TOP_DY: f32 = -79.0;
pub(super) const PERF_USB_TRAY_BOT_DY: f32 = -67.0;
pub(super) const PERF_USB_TRAY_W: f32 = 182.0;
pub(super) const PERF_USB_TRAY_DOME_CHORD: f32 = 81.0;
pub(super) const PERF_USB_TRAY_DOME_H: f32 = 12.0;
pub(super) const PERF_USB_TRAY_STROKE: f32 = 2.0;
/// Type-C receptacle: a stadium on the USB-A receptacle's centre (outer size).
pub(super) const PERF_USB_C_W: f32 = 85.0;
pub(super) const PERF_USB_C_H: f32 = 26.0;
pub(super) const PERF_USB_C_STROKE: f32 = 3.0;

/// One slot of the USB stack. USB 2 is USB 1 moved down the column: same
/// casing, band, legends and STOP bar, with a Type-C receptacle.
pub(super) struct UsbSlot {
    /// Downward shift from USB 1, ref units.
    pub off_y: f32,
    pub name: &'static str,
    /// Current after the DC mark.
    pub amps: &'static str,
    /// DC mark offset from the slot's centre line; the rating is centred as a
    /// whole (ref units).
    pub dc_off_x: f32,
    pub type_c: bool,
    pub lamp: Lamp,
    pub stop: Btn,
    pub id: &'static str,
}

pub(super) const USB_1: UsbSlot = UsbSlot {
    off_y: 0.0,
    name: "USB 1",
    amps: "1 A",
    dc_off_x: 0.0,
    type_c: false,
    lamp: Lamp::Slot1,
    stop: Btn::UsbStop,
    id: "usb_stop",
};

pub(super) const USB_2: UsbSlot = UsbSlot {
    off_y: 462.0,
    name: "USB 2",
    amps: "1.5 A",
    dc_off_x: -11.8,
    type_c: true,
    lamp: Lamp::Slot2,
    stop: Btn::Usb2Stop,
    id: "usb2_stop",
};

/// Draws the casing, light band, port housing, receptacle and STOP bar of one
/// USB slot. The legends are drawn in statics.rs.
pub(super) fn draw_usb_slot(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    layout: &UiScale,
    slot: &UsbSlot,
) {
    let shift = Vec2::new(0.0, layout.sc(slot.off_y));
    let (r, g, b) = app.mosi().rgb(slot.lamp).unwrap_or_default();
    let lit = app.mosi().led_color(mosi_frame::LedPart::Slot, r, g, b);
    let usb_drive = mosi_frame::led_drive_factor(r, g, b).unwrap_or(0.0);

    let mount_center =
        layout.sp_in_rect(PERF_TRANSPORT_COL_REF, PERF_U_USB_MOUNT, PERF_V_USB_MOUNT) + shift;
    let u = |v: f32| layout.sc(v);
    let mount_rect = Rect::from_center_size(mount_center, Vec2::splat(u(usb_casing::CASING)));

    paint_collected(p, |list| usb_casing::collect_casing(list, mount_rect, &u));
    paint_usb_band(p, layout, mount_rect, lit, usb_drive);
    let connector_rect = usb_casing::port_rect(mount_center, &u);
    paint_collected(p, |list| {
        usb_casing::collect_port_housing(list, mount_rect, connector_rect, &u);
    });

    if !slot.type_c {
        crate::app::ui::draw_usb_tray(
            p,
            crate::app::ui::UsbTraySpec {
                centre_x: mount_center.x,
                top: mount_center.y + layout.sc(PERF_USB_TRAY_TOP_DY),
                bottom: mount_center.y + layout.sc(PERF_USB_TRAY_BOT_DY),
                half_w: layout.sc(PERF_USB_TRAY_W) * 0.5,
                dome_chord: layout.sc(PERF_USB_TRAY_DOME_CHORD),
                dome_h: layout.sc(PERF_USB_TRAY_DOME_H),
                stroke: layout.sc(PERF_USB_TRAY_STROKE),
            },
        );
    }

    if slot.type_c {
        paint_usb_c(p, layout, connector_rect);
    } else {
        paint_collected(p, |list| {
            usb_casing::collect_usb_a(list, connector_rect, &u)
        });
        // Reserve the mount's hit area; no click handler uses it yet.
        let _resp = ui.interact(
            mount_rect,
            ui.id().with("usb_mount_open"),
            egui::Sense::click(),
        );
    }
    draw_usb_stop(app, ui, layout, slot, shift);
}

/// Paints what `collect` adds to a fresh [`ShapeList`].
fn paint_collected(p: &egui::Painter, collect: impl FnOnce(&mut ShapeList)) {
    let mut list = ShapeList::default();
    collect(&mut list);
    p.extend(list.into_shapes());
}

/// The light band on the casing's cavity floor, across its full width. It is
/// dim while the slot is idle and lit while the lamp is on.
fn paint_usb_band(
    p: &egui::Painter,
    layout: &UiScale,
    mount_rect: Rect,
    lit: Option<Color32>,
    usb_drive: f32,
) {
    let br = layout.sc(usb_casing::CASING_BOTTOM_R);
    let inset = layout.sc(usb_casing::CASING_INNER);
    let band_h = layout.sc(PERF_USB_STRIP_H);
    let band = Rect::from_min_max(
        Pos2::new(
            mount_rect.left() + inset,
            mount_rect.bottom() - inset - band_h,
        ),
        Pos2::new(mount_rect.right() - inset, mount_rect.bottom() - inset),
    );
    let strip_col = lit
        .map(|c| c.gamma_multiply(usb_drive))
        .unwrap_or(COL_SILVER.gamma_multiply(0.30));
    p.rect_filled(
        band,
        egui::epaint::CornerRadiusF32 {
            nw: 0.0,
            ne: 0.0,
            sw: br * 0.55,
            se: br * 0.55,
        },
        strip_col,
    );
}

/// Type-C: a stadium on the USB-A receptacle's centre.
fn paint_usb_c(p: &egui::Painter, layout: &UiScale, connector_rect: Rect) {
    let stroke_w = layout.sc(PERF_USB_C_STROKE);
    let pill = Rect::from_center_size(
        connector_rect.center(),
        Vec2::new(layout.sc(PERF_USB_C_W), layout.sc(PERF_USB_C_H)),
    )
    .shrink(stroke_w * 0.5);
    let pill_r = pill.height() * 0.5;
    p.rect_filled(pill, pill_r, COL_DARK);
    p.rect_stroke(
        pill,
        pill_r,
        Stroke::new(stroke_w, COL_SILVER),
        egui::StrokeKind::Middle,
    );
}

/// USB STOP: a slim bar under the slot's light band.
fn draw_usb_stop(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    layout: &UiScale,
    slot: &UsbSlot,
    shift: Vec2,
) {
    let usb_stop_center = layout.sp_in_rect(
        PERF_TRANSPORT_COL_REF,
        PERF_U_USB_STOP_BTN,
        PERF_V_USB_STOP_BTN,
    ) + Vec2::new(layout.sc(PERF_USB_STOP_BTN_OFF_X), 0.0)
        + shift;
    let usb_stop_rect = Rect::from_center_size(
        usb_stop_center,
        Vec2::new(
            layout.sc(PERF_USB_STOP_BTN_W),
            layout.sc(PERF_USB_STOP_BTN_H),
        ),
    );
    let usb_stop_border = DoubleBorderSpec::from_strokes_with_gap(
        StrokeSpec {
            width: layout.sc(PERF_USB_STOP_BTN_INNER_STROKE),
            color: COL_BTN,
        },
        StrokeSpec {
            width: layout.sc(PERF_USB_STOP_BTN_OUTER_STROKE),
            color: COL_SILVER,
        },
        layout.sc(PERF_USB_STOP_BTN_ROUNDING),
    );
    app.btn(
        ui,
        layout,
        ButtonType::Basic,
        usb_stop_rect,
        "",
        layout.sc(0.0),
        None,
        Some(COL_BTN),
        None,
        None,
        None,
        Some(usb_stop_border),
        FontFamily::Proportional,
        slot.id,
        slot.stop,
    );
}
