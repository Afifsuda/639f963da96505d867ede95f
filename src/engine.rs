use std::sync::Arc;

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

use crate::shaders::Backdrop;
use crate::{chat_data, input::ChatInput, renderer};

struct App {
    window: Option<Arc<Window>>,
    state: Option<State>,
    input: ChatInput,
    messages: Vec<chat_data::Message>,
}

struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    ctx: egui::Context,
    egui: EguiWinit,
    renderer: Renderer,
    backdrop: Backdrop,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            state: None,
            input: ChatInput::default(),
            messages: chat_data::initial_messages(),
        }
    }

    fn render(&mut self) {
        let (Some(window), Some(state)) = (self.window.as_ref(), self.state.as_mut()) else {
            return;
        };
        let raw = state.egui.take_egui_input(window);
        let output = state.ctx.run(raw, |ctx| {
            renderer::draw_ui(ctx, &mut self.input, &mut self.messages);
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
        state.backdrop.prepare(
            &state.queue,
            size.width,
            size.height,
            window.scale_factor() as f32,
        );
        let screen = ScreenDescriptor {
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
        state
            .renderer
            .update_buffers(&state.device, &state.queue, &mut encoder, &jobs, &screen);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kamera-sdf-backdrop"),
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
            state.backdrop.draw(&mut pass);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kamera-chat-ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            state
                .renderer
                .render(&mut pass.forget_lifetime(), &jobs, &screen);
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
        let ctx = egui::Context::default();
        let egui_state = EguiWinit::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            None,
            Some(2048),
        );
        let renderer = Renderer::new(&device, config.format, None, 1, false);
        let backdrop = Backdrop::new(&device, config.format);
        self.state = Some(State {
            surface,
            device,
            queue,
            config,
            ctx,
            egui: egui_state,
            renderer,
            backdrop,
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

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {}
}

#[cfg(target_os = "android")]
pub fn run_android(app: AndroidApp) {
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
pub fn run_desktop() {
    EventLoop::new()
        .expect("create event loop")
        .run_app(&mut App::new())
        .expect("run event loop");
}
