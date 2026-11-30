//! egui-wgpu supplies the native WGSL text and shape pipelines.
//! Keep chat-specific GPU palette and corner parameters centralized here.
pub const CHAT_CORNER_RADIUS: u8 = 18;
pub const COMPOSER_CORNER_RADIUS: u8 = 25;
pub const SELECTION_ALPHA: u8 = 85;

pub fn selection_rgba() -> [u8; 4] {
    [37, 99, 235, SELECTION_ALPHA]
}
