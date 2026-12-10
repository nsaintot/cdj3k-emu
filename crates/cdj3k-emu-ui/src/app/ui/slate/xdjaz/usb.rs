//! The XDJ-AZ's USB slots: the CDJ-3000X's USB-A casing (see
//! [`usb_casing`]) scaled to each slot's outline, the slots' lamps, the USB
//! STOP keys, and the USB tridents printed by the slots' legends.

use cdj3k_emu_panel::{Btn, Lamp};

use super::keys::MEMORY_KEY;
use super::lamp_tint;
use super::layout::{self, Spot};
use super::paint::{self, len, pt, rect, stroke, LINE, PRINT};
use crate::app::ui::draw_cache::ShapeList;
use crate::app::ui::{collect_usb_trident, usb_casing, UiScale, COL_BLACK, COL_DARK, COL_RED};
use crate::app::CdjApp;

/// The USB trident's size in drawing units per unit of its own drawing, which
/// is 70 units wide.
const USB_SIGN_SCALE: f32 = 0.44;
const USB_STOP_KEYS: [(&str, Btn); 2] =
    [("usb_stop_1", Btn::UsbStop), ("usb_stop_2", Btn::Usb2Stop)];

/// The slots and their unlit lamp bars. [`draw_usb_controls`] paints the
/// lamps' light over the bars.
pub(super) fn collect_usb_slots(list: &mut ShapeList, layout: &UiScale) {
    for (slot, lamp) in layout::USB_SLOTS.into_iter().zip(layout::USB_LEDS) {
        collect_usb_slot(list, layout, slot);
        let outline = rect(layout, lamp, 0.0);
        let fine = stroke(layout, paint::FINE, LINE);
        list.rect_stroke(outline, outline.height() * 0.5, fine);
        let bar = outline.shrink(len(layout, layout::USB_LED_INSET));
        list.rect_filled(bar, bar.height() * 0.5, COL_DARK);
        list.rect_stroke(bar, bar.height() * 0.5, fine);
    }
}

/// A USB slot, scaled so that its casing's outer stroke ends on the slot's
/// outline.
fn collect_usb_slot(list: &mut ShapeList, layout: &UiScale, slot: Spot) {
    let outline = rect(layout, slot, 0.0);
    let s = outline.width() / layout.sc(usb_casing::CASING);
    let u = |v: f32| layout.sc(v) * s;
    let casing = outline.shrink(u(usb_casing::CASING_GAP) + u(usb_casing::CASING_OUTER) * 0.5);
    usb_casing::collect_casing(list, casing, &u);
    let port = usb_casing::port_rect(casing.center(), &u);
    usb_casing::collect_port_housing(list, casing, port, &u);
    usb_casing::collect_usb_a(list, port, &u);
}

/// The USB trident printed left of each USB port's legend.
pub(super) fn collect_usb_signs(list: &mut ShapeList, layout: &UiScale) {
    for (x, y) in layout::USB_SIGNS {
        collect_usb_trident(
            list,
            |u, v| pt(layout, x + u * USB_SIGN_SCALE, y + v * USB_SIGN_SCALE),
            |v| len(layout, v * USB_SIGN_SCALE),
            (0.0, 0.0),
            PRINT,
        );
    }
}

/// The slots' lamps, lit red, and the USB STOP keys.
pub(super) fn draw_usb_controls(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    layout: &UiScale,
) {
    for (spot, lamp) in layout::USB_LEDS.into_iter().zip([Lamp::Slot1, Lamp::Slot2]) {
        if let Some(c) = lamp_tint(app.mosi().lamp(lamp), COL_RED) {
            let bar = rect(layout, spot, 0.0).shrink(len(layout, layout::USB_LED_INSET));
            p.rect_filled(bar, bar.height() * 0.5, c);
        }
    }
    for (spot, (id, btn)) in layout::USB_STOPS.into_iter().zip(USB_STOP_KEYS) {
        let key = MEMORY_KEY.place(layout, spot, 0.0);
        app.circle_btn(
            ui,
            layout,
            key.centre,
            key.radius,
            Some(COL_BLACK),
            None,
            "",
            None,
            None,
            key.font,
            None,
            Some(key.border),
            id,
            btn,
        );
    }
}
