//! Unicode cursor helpers used with glyphon’s GPU glyph atlas.
use unicode_segmentation::UnicodeSegmentation;

pub fn grapheme_boundaries(text: &str) -> Vec<usize> {
    let mut boundaries: Vec<_> = text
        .grapheme_indices(true)
        .map(|(index, _)| index)
        .collect();
    boundaries.push(text.len());
    boundaries
}

pub fn max_text_width(available: f32) -> f32 {
    ((available * 0.74).min(560.0) - 28.0).max(64.0)
}
