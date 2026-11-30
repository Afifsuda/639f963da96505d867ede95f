use egui::{Color32, Frame, Margin, Rounding, Stroke, Visuals};

pub const PAGE: Color32 = Color32::from_rgb(244, 246, 249);
pub const BLUE: Color32 = Color32::from_rgb(37, 99, 235);
pub const INK: Color32 = Color32::from_rgb(30, 41, 59);
pub const MUTED: Color32 = Color32::from_rgb(100, 116, 139);
pub const BUBBLE_RADIUS: u8 = crate::shaders::CHAT_CORNER_RADIUS;
pub const COMPOSER_RADIUS: u8 = crate::shaders::COMPOSER_CORNER_RADIUS;

pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::light();
    visuals.panel_fill = PAGE;
    visuals.window_fill = PAGE;
    let selection = crate::shaders::selection_rgba();
    visuals.selection.bg_fill =
        Color32::from_rgba_unmultiplied(selection[0], selection[1], selection[2], selection[3]);
    visuals.selection.stroke = Stroke::new(1.0, BLUE);
    ctx.set_visuals(visuals);
}

pub fn bubble(mine: bool) -> Frame {
    Frame::none()
        .fill(if mine { BLUE } else { Color32::WHITE })
        .stroke(if mine {
            Stroke::NONE
        } else {
            Stroke::new(0.5, Color32::from_gray(228))
        })
        .rounding(Rounding::same(BUBBLE_RADIUS as f32))
        .inner_margin(Margin::symmetric(14.0, 10.0))
}

pub fn composer() -> Frame {
    Frame::none()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(0.5, Color32::from_gray(225)))
        .rounding(Rounding::same(COMPOSER_RADIUS as f32))
        .inner_margin(Margin::symmetric(6.0, 4.0))
}
