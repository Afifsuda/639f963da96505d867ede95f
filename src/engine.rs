use std::sync::{Arc, Mutex};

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

#[cfg(target_os = "android")]
type PlatformContext = AndroidApp;
#[cfg(not(target_os = "android"))]
type PlatformContext = ();

struct App {
    platform: PlatformContext,
    window: Option<Arc<Window>>,
    state: Option<State>,
    input: ChatInput,
    messages: Vec<chat_data::Message>,
    copied_gpu_error: Option<String>,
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
    gpu_error: Arc<Mutex<Option<String>>>,
}

impl App {
    fn new(platform: PlatformContext) -> Self {
        Self {
            platform,
            window: None,
            state: None,
            input: ChatInput::default(),
            messages: chat_data::initial_messages(),
            copied_gpu_error: None,
        }
    }

    fn render(&mut self) {
        let platform = &self.platform;
        let (Some(window), Some(state)) = (self.window.as_ref(), self.state.as_mut()) else {
            return;
        };
        let raw = state.egui.take_egui_input(window);
        let gpu_error = state.gpu_error.lock().ok().and_then(|error| error.clone());
        if let Some(error) = gpu_error.as_ref() {
            if self.copied_gpu_error.as_ref() != Some(error) {
                report_error(platform, error);
                state.ctx.copy_text(error.clone());
                self.copied_gpu_error = Some(error.clone());
            }
        }
        let output = state.ctx.run(raw, |ctx| {
            renderer::draw_ui(
                ctx,
                &mut self.input,
                &mut self.messages,
                gpu_error.as_deref(),
            );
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
                let message = "GPU surface was lost or outdated; it is being recreated.";
                report_error(platform, message);
                if let Ok(mut error) = state.gpu_error.lock() {
                    *error = Some(message.into());
                }
                state.surface.configure(&state.device, &state.config);
                window.request_redraw();
                return;
            }
            Err(error) => {
                let message = format!("GPU surface frame failed: {error}");
                report_error(platform, &message);
                if let Ok(mut diagnostic) = state.gpu_error.lock() {
                    *diagnostic = Some(message);
                }
                window.request_redraw();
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
                    report_error(&self.platform, &format!("Window creation failed: {error}"));
                    return;
                }
            };
        let instance = wgpu::Instance::default();
        let surface = match instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(error) => {
                report_error(
                    &self.platform,
                    &format!("GPU surface creation failed: {error}"),
                );
                return;
            }
        };
        let request_adapter = |power_preference| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            }))
        };
        let adapter = request_adapter(wgpu::PowerPreference::HighPerformance)
            .or_else(|| request_adapter(wgpu::PowerPreference::LowPower));
        let adapter = match adapter {
            Some(adapter) => adapter,
            None => {
                report_error(
                    &self.platform,
                    "No compatible GPU adapter was found using high-performance or low-power selection",
                );
                return;
            }
        };
        let device_descriptor = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        };
        let (device, queue) =
            match pollster::block_on(adapter.request_device(&device_descriptor, None)) {
                Ok(pair) => pair,
                Err(error) => {
                    report_error(
                        &self.platform,
                        &format!("GPU device creation failed: {error}"),
                    );
                    return;
                }
            };
        let gpu_error = Arc::new(Mutex::new(None::<String>));
        let error_slot = gpu_error.clone();
        let redraw_window = Arc::downgrade(&window);
        device.on_uncaptured_error(Box::new(move |error| {
            let message = format!("Uncaptured wgpu error: {error}");
            log::error!("{message}");
            if let Ok(mut diagnostic) = error_slot.lock() {
                *diagnostic = Some(message);
            }
            if let Some(window) = redraw_window.upgrade() {
                window.request_redraw();
            }
        }));
        let size = window.inner_size();
        let capabilities = surface.get_capabilities(&adapter);
        if capabilities.formats.is_empty() || capabilities.alpha_modes.is_empty() {
            report_error(
                &self.platform,
                "GPU surface returned no supported pixel format or alpha mode",
            );
            return;
        }
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: capabilities
                .formats
                .iter()
                .copied()
                .find(wgpu::TextureFormat::is_srgb)
                .or_else(|| capabilities.formats.first().copied())
                .unwrap_or(capabilities.formats[0]),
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
            gpu_error,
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
        .with_android_app(app.clone())
        .build()
        .expect("create Android event loop");
    if let Err(error) = event_loop.run_app(&mut App::new(app)) {
        log::error!("event loop: {error}");
    }
}

#[cfg(not(target_os = "android"))]
pub fn run_desktop() {
    EventLoop::new()
        .expect("create event loop")
        .run_app(&mut App::new(()))
        .expect("run event loop");
}

#[cfg(target_os = "android")]
fn report_error(app: &AndroidApp, message: &str) {
    log::error!("KAMERA_STARTUP_OR_GPU_ERROR: {message}");
    if let Err(error) = copy_error_to_clipboard(app, message) {
        log::error!("Could not copy the Kamera error to clipboard: {error}");
    }
}

#[cfg(not(target_os = "android"))]
fn report_error(_platform: &PlatformContext, message: &str) {
    log::error!("KAMERA_STARTUP_OR_GPU_ERROR: {message}");
}

#[cfg(target_os = "android")]
fn copy_error_to_clipboard(app: &AndroidApp, message: &str) -> Result<(), String> {
    use jni::{jni_sig, jni_str, objects::JValue, refs::Global, JavaVM};

    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        let activity_raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<jni::objects::JObject>>(&activity_raw)? };
        let service_name = env.new_string("clipboard")?;
        let clipboard = env
            .call_method(
                activity.as_ref(),
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(service_name.as_ref())],
            )?
            .l()?;
        let label = env.new_string("Kamera GPU error")?;
        let text = env.new_string(message)?;
        let clip = env
            .call_static_method(
                jni_str!("android/content/ClipData"),
                jni_str!("newPlainText"),
                jni_sig!(
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
                ),
                &[
                    JValue::Object(label.as_ref()),
                    JValue::Object(text.as_ref()),
                ],
            )?
            .l()?;
        env.call_method(
            &clipboard,
            jni_str!("setPrimaryClip"),
            jni_sig!("(Landroid/content/ClipData;)V"),
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    })
    .map_err(|error| error.to_string())
}
