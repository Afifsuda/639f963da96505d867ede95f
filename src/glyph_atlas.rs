//! Text measurement is supplied by egui's native GPU font atlas.
use egui::{FontId, Ui};

pub fn measure(ui: &Ui, text: &str) -> f32 {
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(
                text.to_owned(),
                FontId::proportional(15.0),
                egui::Color32::WHITE,
            )
            .size()
            .x
    })
}

pub fn grapheme_boundaries(text: &str) -> Vec<usize> {
    let mut boundaries: Vec<_> = text.char_indices().map(|(index, _)| index).collect();
    boundaries.push(text.len());
    boundaries
}

pub fn max_bubble_width(available: f32) -> f32 {
    (available * 0.78).min(480.0).max(80.0)
}
