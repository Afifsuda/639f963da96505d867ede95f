//! Native chat UI rendered by wgpu + egui. No WebView.
use std::sync::Arc;

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, TextEdit, Vec2};
use egui_wgpu::{Renderer, ScreenDescriptor};
use egui_winit::State as EguiWinit;
#[cfg(target_os = "android")]
use winit::platform::android::{activity::AndroidApp, EventLoopBuilderExtAndroid};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

const PAGE: Color32 = Color32::from_rgb(244, 246, 249);
const BLUE: Color32 = Color32::from_rgb(37, 99, 235);
const INK: Color32 = Color32::from_rgb(30, 41, 59);
const MUTED: Color32 = Color32::from_rgb(100, 116, 139);

struct Message {
    mine: bool,
    text: String,
}

struct App {
    window: Option<Arc<Window>>,
    state: Option<State>,
    input: String,
    messages: Vec<Message>,
}

struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    ctx: egui::Context,
    egui: EguiWinit,
    renderer: Renderer,
}

impl App {
    fn new() -> Self {
        let samples = [
            (
                false,
                "Ini pesan riwayat lama di bagian paling atas buat tes scroll panjang 📜",
            ),
            (
                true,
                "Oke sip, chat ini sekarang dirender native dengan Rust dan wgpu!",
            ),
            (
                false,
                "Bubble menyesuaikan teks pendek dan panjang, termasuk kata tanpa spasi.",
            ),
            (
                true,
                "Teks panjang tetap wrap rapi dan tidak meluber keluar layar.",
            ),
            (
                false,
                "Scroll chat mendukung sentuhan dan bisa digeser dengan halus ⚡",
            ),
            (
                true,
                "Cursor serta seleksi teks memakai kontrol native egui 🦀",
            ),
            (false, "Coba ketik pesan baru lewat kolom di bagian bawah."),
        ];
        let messages = (0..120)
            .map(|index| {
                let (mine, text) = samples[index % samples.len()];
                Message {
                    mine,
                    text: format!("#{} — {}", index + 1, text),
                }
            })
            .collect();

        Self {
            window: None,
            state: None,
            input: String::new(),
            messages,
        }
    }

    fn draw_ui(ctx: &egui::Context, input: &mut String, messages: &mut Vec<Message>) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(PAGE).inner_margin(Margin::same(14)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(BLUE).size(18.0));
                    ui.heading("Kamera");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("native Rust · wgpu").small().color(MUTED));
                    });
                });
                ui.add_space(6.0);

                let composer_height = 54.0;
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - composer_height).max(80.0))
                    .show(ui, |ui| {
                        let max_bubble_width = (ui.available_width() * 0.78).min(480.0);
                        for message in messages.iter() {
                            let bubble = Frame::new()
                                .fill(if message.mine { BLUE } else { Color32::WHITE })
                                .stroke(if message.mine {
                                    Stroke::NONE
                                } else {
                                    Stroke::new(0.5, Color32::from_gray(228))
                                })
                                .corner_radius(CornerRadius::same(18))
                                .inner_margin(Margin::symmetric(14, 10));
                            let text_color = if message.mine { Color32::WHITE } else { INK };
                            let mut add_bubble = |ui: &mut egui::Ui| {
                                bubble.show(ui, |ui| {
                                    ui.set_max_width(max_bubble_width);
                                    ui.label(RichText::new(&message.text).color(text_color));
                                });
                            };
                            if message.mine {
                                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                    add_bubble(ui);
                                });
                            } else {
                                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                                    add_bubble(ui);
                                });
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
                    let mut response = None;
                    let mut send_clicked = false;
                    Frame::new()
                        .fill(Color32::WHITE)
                        .stroke(Stroke::new(0.5, Color32::from_gray(225)))
                        .corner_radius(CornerRadius::same(23))
                        .inner_margin(Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            ui.set_width(capsule_width - 12.0);
                            ui.horizontal(|ui| {
                                let text_width = (ui.available_width() - 44.0).max(32.0);
                                response = Some(
                                    ui.add_sized(
                                        Vec2::new(text_width, 38.0),
                                        TextEdit::singleline(input)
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

                    let enter = response.is_some_and(|response| response.lost_focus())
                        && ui.input(|state| state.key_pressed(egui::Key::Enter));
                    if (send_clicked || enter) && !input.trim().is_empty() {
                        messages.push(Message {
                            mine: true,
                            text: input.trim().to_owned(),
                        });
                        input.clear();
                    }
                });
            });
    }

    fn render(&mut self) {
        let (Some(window), Some(state)) = (self.window.as_ref(), self.state.as_mut()) else {
            return;
        };
        let raw = state.egui.take_egui_input(window);
        let output = state.ctx.run(raw, |ctx| {
            Self::draw_ui(ctx, &mut self.input, &mut self.messages);
        });
        state
            .egui
            .handle_platform_output(window, output.platform_output);

        for (id, delta) in &output.textures_delta.set {
            state
                .renderer
                .update_texture(&state.device, &state.queue, *id, delta);
        }
        let jobs = state.ctx.tessellate(output.shapes, output.pixels_per_point);
        let size = window.inner_size();
        let descriptor = ScreenDescriptor {
            size_in_pixels: [size.width, size.height],
            pixels_per_point: output.pixels_per_point,
        };
        let frame = match state.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                state.surface.configure(&state.device, &state.config);
                window.request_redraw();
                return;
            }
            Err(error) => {
                log::error!("surface frame: {error}");
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = state
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("kamera-native-ui"),
            });
        state.renderer.update_buffers(
            &state.device,
            &state.queue,
            &mut encoder,
            &jobs,
            &descriptor,
        );
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kamera-chat-ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 244.0 / 255.0,
                            g: 246.0 / 255.0,
                            b: 249.0 / 255.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            state
                .renderer
                .render(&mut pass.forget_lifetime(), &jobs, &descriptor);
        }
        state.queue.submit(Some(encoder.finish()));
        frame.present();
        for id in &output.textures_delta.free {
            state.renderer.free_texture(id);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window =
            match event_loop.create_window(Window::default_attributes().with_title("Kamera")) {
                Ok(window) => Arc::new(window),
                Err(error) => {
                    log::error!("window creation: {error}");
                    return;
                }
            };
        let instance = wgpu::Instance::default();
        let surface = match instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(error) => {
                log::error!("surface creation: {error}");
                return;
            }
        };
        let adapter =
            match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })) {
                Some(adapter) => adapter,
                None => {
                    log::error!("No compatible GPU adapter");
                    return;
                }
            };
        let (device, queue) = match pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor::default(), None),
        ) {
            Ok(pair) => pair,
            Err(error) => {
                log::error!("GPU device: {error}");
                return;
            }
        };
        let size = window.inner_size();
        let capabilities = surface.get_capabilities(&adapter);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: capabilities.formats[0],
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: capabilities.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let context = egui::Context::default();
        let egui_state = EguiWinit::new(
            context.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            Some(2048),
        );
        let renderer = Renderer::new(&device, config.format, None, 1, false);
        self.state = Some(State {
            surface,
            device,
            queue,
            config,
            ctx: context,
            egui: egui_state,
            renderer,
        });
        self.window = Some(window.clone());
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let (Some(window), Some(state)) = (self.window.as_ref(), self.state.as_mut()) {
            let response = state.egui.on_window_event(window, &event);
            if response.repaint {
                window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.render(),
            WindowEvent::Resized(size) => {
                if let Some(state) = self.state.as_mut() {
                    state.config.width = size.width.max(1);
                    state.config.height = size.height.max(1);
                    state.surface.configure(&state.device, &state.config);
                }
            }
            _ => {}
        }
        let _ = id;
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Trace),
    );
    let event_loop = EventLoop::builder()
        .with_android_app(app)
        .build()
        .expect("create Android event loop");
    if let Err(error) = event_loop.run_app(&mut App::new()) {
        log::error!("event loop: {error}");
    }
}

#[cfg(not(target_os = "android"))]
fn main() {
    EventLoop::new()
        .expect("create event loop")
        .run_app(&mut App::new())
        .expect("run event loop");
}
