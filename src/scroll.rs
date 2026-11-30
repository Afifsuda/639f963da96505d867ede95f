use egui::{ScrollArea, Ui};

pub fn chat_area(ui: &mut Ui, composer_height: f32) -> ScrollArea {
    ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .max_height((ui.available_height() - composer_height).max(80.0))
}
