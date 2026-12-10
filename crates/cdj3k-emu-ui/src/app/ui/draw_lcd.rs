//! The main LCD: its glass in a thin bezel, the guest's display stream on it,
//! and touch.
//!
//! Every player uses this LCD; a slate supplies only the bezel's position.

use egui::{Color32, FontId, Pos2, Rect};

use crate::app::CdjApp;

use super::{
    draw_bordered_rect_section, DoubleBorderSpec, StrokeSpec, UiScale, COL_LCD_BG, COL_SILVER,
};

/// Bezel width around the glass.
const LCD_BEZEL_REF: f32 = 4.0;
/// Corner radius of the bezel.
const LCD_ROUNDING_REF: f32 = 10.0;
/// Font size of the placeholder text shown while the stream is absent or popped
/// out.
const LCD_PLACEHOLDER_FONT_SIZE: f32 = 44.0;

/// Draws the LCD with its bezel's outer edge at `bezel`, in reference units.
pub(super) fn draw_main_lcd(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    layout: &UiScale,
    bezel: Rect,
) {
    draw_lcd(app, ui, p, layout, bezel, None);
}

/// Draws the LCD's bezel at `bezel` and the picture over it at `picture`,
/// both in reference units. The picture covers the bezel's border where they
/// overlap.
pub(super) fn draw_main_lcd_over_bezel(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    layout: &UiScale,
    bezel: Rect,
    picture: Rect,
) {
    draw_lcd(app, ui, p, layout, bezel, Some(picture));
}

fn draw_lcd(
    app: &mut CdjApp,
    ui: &mut egui::Ui,
    p: &egui::Painter,
    layout: &UiScale,
    bezel: Rect,
    picture: Option<Rect>,
) {
    let bezel_rounding = layout.sc(LCD_ROUNDING_REF);
    let bezel_rect = layout.sr(bezel.left(), bezel.top(), bezel.width(), bezel.height());
    p.rect_filled(bezel_rect, bezel_rounding, Color32::from_rgb(10, 10, 12));

    let bezel_px = layout.sc(LCD_BEZEL_REF);
    let glass = bezel_rect.shrink(bezel_px);
    let display_rounding = (bezel_rounding - bezel_px).max(2.0);
    p.rect_filled(glass, display_rounding, COL_LCD_BG);
    let border = DoubleBorderSpec::from_strokes_with_gap(
        StrokeSpec {
            width: layout.sc(LCD_BEZEL_REF),
            color: COL_SILVER,
        },
        StrokeSpec {
            width: layout.sc(LCD_BEZEL_REF),
            color: COL_SILVER,
        },
        layout.sc(1.0),
    );
    let display_rect = match picture {
        Some(r) => {
            draw_bordered_rect_section(p, glass, None, None, border);
            let r = layout.sr(r.left(), r.top(), r.width(), r.height());
            p.rect_filled(r, 0.0, COL_LCD_BG);
            r
        }
        None => glass,
    };
    app.bloom_excludes.push(display_rect);

    paint_lcd_content(app, p, layout, display_rect);

    // Touch is handled by the popout viewport when the LCD is detached.
    if !app.main_screen_popped {
        let touch = capture_lcd_touch(ui, display_rect, "lcd_touch");
        app.apply_lcd_touch(touch);
    }

    if picture.is_none() {
        draw_bordered_rect_section(p, glass, None, None, border);
    }
}

/// Draws what the glass shows: the display stream, dimmed while it is not
/// connected, or a placeholder while it connects or is popped out.
fn paint_lcd_content(app: &CdjApp, p: &egui::Painter, layout: &UiScale, display_rect: Rect) {
    let uv_full = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if app.main_screen_popped {
        p.text(
            display_rect.center(),
            egui::Align2::CENTER_CENTER,
            "↗ external window",
            FontId::proportional(layout.sc(LCD_PLACEHOLDER_FONT_SIZE)),
            Color32::from_rgb(60, 60, 70),
        );
    } else if !app.lcds_blanked {
        if let Some(tex_id) = app.textures.main_id {
            if app.display_stream.is_connected() {
                p.image(tex_id, display_rect, uv_full, Color32::WHITE);
            } else {
                p.image(
                    tex_id,
                    display_rect,
                    uv_full,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 60),
                );
            }
        }
        if !app.display_stream.is_connected() {
            p.text(
                display_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("connecting {}…", app.display_stream.addr_str()),
                FontId::proportional(layout.sc(LCD_PLACEHOLDER_FONT_SIZE)),
                Color32::from_rgb(60, 60, 70),
            );
        }
    }
}

/// Reads the pointer state over the glass at `display_rect` in the form the
/// touch encoder expects; `id` keys the interaction.
pub(in crate::app) fn capture_lcd_touch(
    ui: &mut egui::Ui,
    display_rect: Rect,
    id: &str,
) -> crate::app::LcdTouchCapture {
    let lcd_resp = ui.interact(
        display_rect,
        ui.id().with(id),
        egui::Sense::click_and_drag(),
    );
    crate::app::LcdTouchCapture {
        hovered: lcd_resp.hovered(),
        scroll_y: crate::app::scroll::raw_delta(ui).y,
        pointer_moved: ui.input(|i| i.pointer.delta().length_sq() > 0.0),
        is_down: lcd_resp.is_pointer_button_down_on(),
        ctrl: ui.input(|i| i.modifiers.ctrl),
        right_down: ui.input(|i| {
            i.pointer.button_down(egui::PointerButton::Secondary)
                && i.pointer
                    .hover_pos()
                    .is_some_and(|p| display_rect.contains(p))
        }),
        interact_pos: lcd_resp.interact_pointer_pos(),
        display_rect,
    }
}
