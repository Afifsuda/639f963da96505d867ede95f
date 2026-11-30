use std::sync::{Arc, Mutex};

#[cfg(target_os = "android")]
use winit::platform::android::{activity::AndroidApp, EventLoopBuilderExtAndroid};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, Ime, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

use crate::{chat_data, input::ChatInput, renderer::UiRenderer};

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
    focused: bool,
    scroll: crate::scroll::ChatScroll,
    last_touch_y: f32,
    scrolling: bool,
}

struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: UiRenderer,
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
            focused: false,
            scroll: crate::scroll::ChatScroll {
                content_height: 12000.0,
                ..Default::default()
            },
            last_touch_y: 0.0,
            scrolling: false,
        }
    }

    fn render(&mut self) {
        let platform = &self.platform;
        let (Some(window), Some(state)) = (self.window.as_ref(), self.state.as_mut()) else {
            return;
        };
        let gpu_error = state.gpu_error.lock().ok().and_then(|error| error.clone());
        if let Some(error) = gpu_error.as_ref() {
            if self.copied_gpu_error.as_ref() != Some(error) {
                report_error(platform, error);
                self.copied_gpu_error = Some(error.clone());
            }
        }
        let size = window.inner_size();
        let frame = match state.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                let msg = "GPU surface was lost or outdated; recreating surface.";
                report_error(platform, msg);
                if let Ok(mut e) = state.gpu_error.lock() {
                    *e = Some(msg.into());
                }
                state.surface.configure(&state.device, &state.config);
                window.request_redraw();
                return;
            }
            Err(error) => {
                let msg = format!("GPU surface frame failed: {error}");
                report_error(platform, &msg);
                if let Ok(mut e) = state.gpu_error.lock() {
                    *e = Some(msg);
                }
                window.request_redraw();
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = state
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("kamera-shader-chat-ui"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kamera-wgsl-ui"),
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
            state.renderer.render(
                &state.device,
                &state.queue,
                &mut pass,
                size.width,
                size.height,
                window.scale_factor() as f32,
                &self.input,
                &self.messages,
                gpu_error.as_deref(),
                self.focused,
                self.scroll.offset,
            );
        }
        state.queue.submit(Some(encoder.finish()));
        frame.present();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window =
            match event_loop.create_window(Window::default_attributes().with_title("Kamera")) {
                Ok(w) => Arc::new(w),
                Err(e) => {
                    report_error(&self.platform, &format!("Window creation failed: {e}"));
                    return;
                }
            };
        window.set_ime_allowed(true);
        let instance = wgpu::Instance::default();
        let surface = match instance.create_surface(window.clone()) {
            Ok(s) => s,
            Err(e) => {
                report_error(&self.platform, &format!("GPU surface creation failed: {e}"));
                return;
            }
        };
        let adapter = |power_preference| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            }))
        };
        let Some(adapter) = adapter(wgpu::PowerPreference::HighPerformance)
            .or_else(|| adapter(wgpu::PowerPreference::LowPower))
        else {
            report_error(&self.platform, "No compatible GPU adapter was found");
            return;
        };
        let descriptor = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        };
        let (device, queue) = match pollster::block_on(adapter.request_device(&descriptor, None)) {
            Ok(pair) => pair,
            Err(e) => {
                report_error(&self.platform, &format!("GPU device creation failed: {e}"));
                return;
            }
        };
        let gpu_error = Arc::new(Mutex::new(None::<String>));
        let error_slot = gpu_error.clone();
        let redraw = Arc::downgrade(&window);
        device.on_uncaptured_error(Box::new(move |error| {
            let msg = format!("Uncaptured wgpu error: {error}");
            log::error!("{msg}");
            if let Ok(mut diagnostic) = error_slot.lock() {
                *diagnostic = Some(msg);
            }
            if let Some(window) = redraw.upgrade() {
                window.request_redraw();
            }
        }));
        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        if caps.formats.is_empty() || caps.alpha_modes.is_empty() {
            report_error(
                &self.platform,
                "GPU surface returned no supported format or alpha mode",
            );
            return;
        }
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: caps
                .formats
                .iter()
                .copied()
                .find(wgpu::TextureFormat::is_srgb)
                .unwrap_or(caps.formats[0]),
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        let renderer = UiRenderer::new(&device, &queue, config.format);
        self.state = Some(State {
            surface,
            device,
            queue,
            config,
            renderer,
            gpu_error,
        });
        self.window = Some(window.clone());
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.render(),
            WindowEvent::Resized(size) => {
                if let Some(s) = self.state.as_mut() {
                    s.config.width = size.width.max(1);
                    s.config.height = size.height.max(1);
                    s.surface.configure(&s.device, &s.config);
                }
                if let Some(w) = self.window.as_ref() {
                    w.request_redraw();
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                if self.focused {
                    self.input.draft.push_str(&text);
                }
                if let Some(w) = self.window.as_ref() {
                    w.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match event.logical_key {
                    Key::Named(NamedKey::Enter) => {
                        self.input.submit(&mut self.messages);
                    }
                    Key::Named(NamedKey::Backspace) => {
                        if let Some(start) =
                            crate::glyph_atlas::grapheme_boundaries(&self.input.draft)
                                .get(
                                    crate::glyph_atlas::grapheme_boundaries(&self.input.draft)
                                        .len()
                                        .saturating_sub(2),
                                )
                                .copied()
                        {
                            self.input.draft.truncate(start);
                        }
                    }
                    _ => {}
                }
                if let Some(w) = self.window.as_ref() {
                    w.request_redraw();
                }
            }
            WindowEvent::Touch(touch) => match touch.phase {
                TouchPhase::Started => {
                    let x = touch.location.x as f32;
                    let y = touch.location.y as f32;
                    self.last_touch_y = y;
                    let height = self
                        .window
                        .as_ref()
                        .map(|w| w.inner_size().height as f32)
                        .unwrap_or(0.0);
                    let composer_y = height
                        - 68.0
                            * self
                                .window
                                .as_ref()
                                .map(|w| w.scale_factor() as f32)
                                .unwrap_or(1.0);
                    self.scrolling = y < composer_y;
                    if !self.scrolling {
                        self.handle_touch(x, y);
                    }
                }
                TouchPhase::Moved if self.scrolling => {
                    let y = touch.location.y as f32;
                    self.scroll.drag(self.last_touch_y - y);
                    self.last_touch_y = y;
                    if let Some(w) = self.window.as_ref() {
                        w.request_redraw();
                    }
                }
                TouchPhase::Ended | TouchPhase::Cancelled => self.scrolling = false,
                _ => {}
            },
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(w) = self.window.as_ref() {
                    w.request_redraw();
                }
                let _ = position;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } => {
                if let Some(w) = self.window.as_ref() {
                    let size = w.inner_size();
                    self.handle_touch(size.width as f32 * 0.5, size.height as f32 - 28.0);
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {}
}

impl App {
    fn handle_touch(&mut self, x: f32, y: f32) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let size = window.inner_size();
        let d = window.scale_factor() as f32;
        let margin = 16.0 * d;
        let cy = size.height as f32 - margin - 52.0 * d;
        let cw = (size.width as f32 - 2.0 * margin).min(680.0 * d);
        let cx = (size.width as f32 - cw) * 0.5;
        let b = 40.0 * d;
        let send = cx + cw - b - 6.0 * d;
        if y >= cy && x >= send {
            self.input.submit(&mut self.messages);
        } else if y >= cy && x >= cx + b + 12.0 * d {
            self.focused = true;
            window.set_ime_allowed(true);
            let _ = window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(x as f64, y as f64),
                winit::dpi::PhysicalSize::new(2, 24),
            );
        } else {
            self.focused = false;
        }
        window.request_redraw();
    }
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
        log::error!("Could not copy Kamera error to clipboard: {error}");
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
        let raw = app.activity_as_ptr().cast();
        let activity = unsafe { env.as_cast_raw::<Global<jni::objects::JObject>>(&raw)? };
        let service = env.new_string("clipboard")?;
        let clipboard = env
            .call_method(
                activity.as_ref(),
                jni_str!("getSystemService"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
                &[JValue::Object(service.as_ref())],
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
    .map_err(|e| e.to_string())
}
