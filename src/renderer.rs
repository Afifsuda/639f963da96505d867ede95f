use egui::{Align, Color32, Layout, Margin, RichText, Sense, Stroke, TextEdit, Vec2};

use crate::{
    chat_data::Message,
    glyph_atlas,
    input::ChatInput,
    scroll,
    style::{self, BLUE, INK, MUTED, PAGE},
};

pub fn draw_ui(
    ctx: &egui::Context,
    input: &mut ChatInput,
    messages: &mut Vec<Message>,
    gpu_error: Option<&str>,
) {
    style::apply(ctx);
    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(PAGE)
                .inner_margin(Margin::same(14.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("●").color(BLUE).size(18.0));
                ui.heading("Kamera");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::Frame::none()
                        .fill(Color32::WHITE)
                        .rounding(egui::Rounding::same(12.0))
                        .inner_margin(Margin::symmetric(8.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} MSG • NATIVE GPU", messages.len()))
                                    .small()
                                    .color(MUTED),
                            );
                        });
                });
            });
            if let Some(error) = gpu_error {
                egui::Frame::none()
                    .fill(Color32::from_rgb(255, 235, 235))
                    .inner_margin(Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("GPU error (copied): {error}"))
                                .color(Color32::from_rgb(160, 20, 20)),
                        );
                    });
            }
            ui.add_space(6.0);

            scroll::chat_area(ui, 54.0).show(ui, |ui| {
                let max_width = glyph_atlas::max_text_width(ui.available_width());
                for message in messages.iter() {
                    let natural_width = glyph_atlas::measure(ui, &message.text)
                        .min(max_width)
                        .max(80.0);
                    let text_color = if message.mine { Color32::WHITE } else { INK };
                    let mut bubble = |ui: &mut egui::Ui| {
                        style::bubble(message.mine).show(ui, |ui| {
                            ui.set_min_width(natural_width);
                            ui.set_max_width(max_width);
                            ui.label(RichText::new(&message.text).size(15.0).color(text_color));
                        });
                    };
                    if message.mine {
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| bubble(ui));
                    } else {
                        ui.with_layout(Layout::left_to_right(Align::Min), |ui| bubble(ui));
                    }
                    ui.add_space(12.0);
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let available = ui.available_width();
                let _plus = ui.add_sized(
                    Vec2::new(42.0, 46.0),
                    egui::Button::new(RichText::new("＋").size(23.0).color(INK))
                        .fill(Color32::WHITE)
                        .stroke(Stroke::new(0.5, Color32::from_gray(225)))
                        .rounding(egui::Rounding::same(23.0)),
                );
                ui.add_space(8.0);
                let capsule_width = (available - 50.0).max(80.0);
                let mut edit_output = None;
                let mut send_clicked = false;
                style::composer().show(ui, |ui| {
                    ui.set_width(capsule_width - 12.0);
                    ui.horizontal(|ui| {
                        let text_width = (ui.available_width() - 44.0).max(32.0);
                        edit_output = Some(
                            TextEdit::singleline(&mut input.draft)
                                .hint_text("Ketik pesan...")
                                .desired_width(text_width)
                                .min_size(Vec2::new(text_width, 38.0))
                                .margin(Margin::symmetric(8.0, 8.0))
                                .frame(false)
                                .show(ui),
                        );
                        send_clicked = ui
                            .add_sized(
                                Vec2::new(38.0, 38.0),
                                egui::Button::new(
                                    RichText::new("➤").size(19.0).color(Color32::WHITE),
                                )
                                .fill(BLUE)
                                .rounding(egui::Rounding::same(19.0)),
                            )
                            .clicked();
                    });
                });
                if let Some(output) = edit_output.as_mut() {
                    if let Some(range) = output.cursor_range.filter(|range| !range.is_empty()) {
                        let [start, end] = range.sorted_cursors();
                        let start_pos = output
                            .galley
                            .pos_from_cursor(&start)
                            .translate(output.galley_pos.to_vec2())
                            .left_center();
                        let end_pos = output
                            .galley
                            .pos_from_cursor(&end)
                            .translate(output.galley_pos.to_vec2())
                            .left_center();
                        let start_rect = egui::Rect::from_center_size(
                            start_pos + Vec2::new(0.0, 12.0),
                            Vec2::splat(24.0),
                        );
                        let end_rect = egui::Rect::from_center_size(
                            end_pos + Vec2::new(0.0, 12.0),
                            Vec2::splat(24.0),
                        );
                        let start_handle = ui.interact(
                            start_rect,
                            output.response.id.with("selection-start-handle"),
                            Sense::drag(),
                        );
                        let end_handle = ui.interact(
                            end_rect,
                            output.response.id.with("selection-end-handle"),
                            Sense::drag(),
                        );
                        let start_handle_pos = start_pos + Vec2::new(0.0, 12.0);
                        let end_handle_pos = end_pos + Vec2::new(0.0, 12.0);
                        ui.painter()
                            .line_segment([start_pos, start_handle_pos], Stroke::new(2.0, BLUE));
                        ui.painter()
                            .line_segment([end_pos, end_handle_pos], Stroke::new(2.0, BLUE));
                        ui.painter().circle_filled(start_handle_pos, 6.0, BLUE);
                        ui.painter().circle_filled(end_handle_pos, 6.0, BLUE);

                        let dragged = if start_handle.dragged() {
                            ui.input(|state| state.pointer.interact_pos())
                                .map(|pos| (true, pos))
                        } else if end_handle.dragged() {
                            ui.input(|state| state.pointer.interact_pos())
                                .map(|pos| (false, pos))
                        } else {
                            None
                        };
                        if let Some((moves_start, pointer_pos)) = dragged {
                            let moving = output
                                .galley
                                .cursor_from_pos(pointer_pos - output.galley_pos);
                            let fixed = if moves_start { end } else { start };
                            output.state.cursor.set_range(Some(if moves_start {
                                egui::text::CursorRange::two(moving, fixed)
                            } else {
                                egui::text::CursorRange::two(fixed, moving)
                            }));
                            output.state.clone().store(ui.ctx(), output.response.id);
                        }
                    }
                }
                let enter = edit_output
                    .as_ref()
                    .is_some_and(|output| output.response.lost_focus())
                    && ui.input(|state| state.key_pressed(egui::Key::Enter));
                if send_clicked || enter {
                    input.submit(messages);
                }
            });
        });
}
