use egui::{Align, Color32, Layout, Margin, RichText, Stroke, TextEdit, Vec2};

use crate::{
    chat_data::Message,
    glyph_atlas,
    input::ChatInput,
    scroll,
    style::{self, BLUE, INK, MUTED, PAGE},
};

pub fn draw_ui(ctx: &egui::Context, input: &mut ChatInput, messages: &mut Vec<Message>) {
    style::apply(ctx);
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(PAGE).inner_margin(Margin::same(14)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("●").color(BLUE).size(18.0));
                ui.heading("Kamera");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("native Rust · wgpu").small().color(MUTED));
                });
            });
            ui.add_space(6.0);

            scroll::chat_area(ui, 54.0).show(ui, |ui| {
                let max_width = glyph_atlas::max_bubble_width(ui.available_width());
                for message in messages.iter() {
                    let natural_width = glyph_atlas::measure(ui, &message.text)
                        .min(max_width)
                        .max(80.0);
                    let text_color = if message.mine { Color32::WHITE } else { INK };
                    let mut bubble = |ui: &mut egui::Ui| {
                        style::bubble(message.mine).show(ui, |ui| {
                            ui.set_min_width(natural_width);
                            ui.set_max_width(max_width);
                            ui.label(RichText::new(&message.text).color(text_color));
                        });
                    };
                    if message.mine {
                        ui.with_layout(Layout::right_to_left(Align::Min), |ui| bubble(ui));
                    } else {
                        ui.with_layout(Layout::left_to_right(Align::Min), |ui| bubble(ui));
                    }
                    ui.add_space(9.0);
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
                        .corner_radius(23),
                );
                ui.add_space(8.0);
                let capsule_width = (available - 50.0).max(80.0);
                let mut edit_response = None;
                let mut send_clicked = false;
                style::composer().show(ui, |ui| {
                    ui.set_width(capsule_width - 12.0);
                    ui.horizontal(|ui| {
                        let text_width = (ui.available_width() - 44.0).max(32.0);
                        edit_response = Some(
                            ui.add_sized(
                                Vec2::new(text_width, 38.0),
                                TextEdit::singleline(&mut input.draft)
                                    .hint_text("Ketik pesan...")
                                    .desired_width(text_width)
                                    .margin(Margin::symmetric(8, 8))
                                    .frame(false),
                            ),
                        );
                        send_clicked = ui
                            .add_sized(
                                Vec2::new(38.0, 38.0),
                                egui::Button::new(
                                    RichText::new("➤").size(19.0).color(Color32::WHITE),
                                )
                                .fill(BLUE)
                                .corner_radius(19),
                            )
                            .clicked();
                    });
                });
                let enter = edit_response.is_some_and(|response| response.lost_focus())
                    && ui.input(|state| state.key_pressed(egui::Key::Enter));
                if send_clicked || enter {
                    input.submit(messages);
                }
            });
        });
}
