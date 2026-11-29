//! Native Rust foundation for the Kamera UI. No WebView is used.
use std::sync::Arc;
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::{ActiveEventLoop, EventLoop}, window::{Window, WindowId}};
#[cfg(target_os = "android")]
use winit::platform::android::{activity::AndroidApp, EventLoopBuilderExtAndroid};

struct App { window: Option<Arc<Window>>, state: Option<State>, startup_error: Option<String> }
struct State { surface: wgpu::Surface<'static>, device: wgpu::Device, queue: wgpu::Queue, config: wgpu::SurfaceConfiguration }

impl App { fn new() -> Self { Self { window: None, state: None, startup_error: None } }
    fn draw(&mut self) { let Some(s) = self.state.as_mut() else { return }; let frame = match s.surface.get_current_texture() { Ok(x) => x, Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => { log::warn!("Surface lost/outdated; reconfiguring"); s.surface.configure(&s.device, &s.config); return }, Err(e) => { log::error!("Surface frame error: {e}"); return } }; let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default()); let mut enc = s.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("kamera-ui") }); { let _pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("background"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.957, g: 0.965, b: 0.976, a: 1.0 }), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, occlusion_query_set: None, timestamp_writes: None }); } s.queue.submit(Some(enc.finish())); frame.present(); }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) { if self.window.is_some() { return } let w = match el.create_window(Window::default_attributes().with_title("Kamera starting")) { Ok(w) => Arc::new(w), Err(e) => { log::error!("WINDOW INIT ERROR: {e}"); self.startup_error = Some(format!("Window init error: {e}")); return; } }; self.window = Some(w.clone()); let result = (|| -> Result<State, String> { let i = wgpu::Instance::default(); let surface = i.create_surface(w.clone()).map_err(|e| format!("Surface error: {e}"))?; let a = pollster::block_on(i.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: Some(&surface), force_fallback_adapter: false })).ok_or_else(|| "No GPU adapter returned".to_string())?; let (device, queue) = pollster::block_on(a.request_device(&wgpu::DeviceDescriptor::default(), None)).map_err(|e| format!("GPU device error: {e}"))?; let size = w.inner_size(); let caps = surface.get_capabilities(&a); let format = *caps.formats.first().ok_or("GPU returned no surface formats")?; let alpha = *caps.alpha_modes.first().ok_or("GPU returned no alpha modes")?; let config = wgpu::SurfaceConfiguration { usage: wgpu::TextureUsages::RENDER_ATTACHMENT, format, width: size.width.max(1), height: size.height.max(1), present_mode: wgpu::PresentMode::Fifo, alpha_mode: alpha, view_formats: vec![], desired_maximum_frame_latency: 2 }; surface.configure(&device, &config); Ok(State { surface, device, queue, config }) })(); match result { Ok(state) => { self.state = Some(state); w.set_title("Kamera"); w.request_redraw(); }, Err(error) => { log::error!("STARTUP ERROR: {error}"); self.startup_error = Some(error.clone()); w.set_title(&format!("Kamera error: {error}")); } } }
    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) { match event { WindowEvent::CloseRequested => el.exit(), WindowEvent::RedrawRequested => self.draw(), WindowEvent::Resized(size) => if let Some(s) = self.state.as_mut() { s.config.width = size.width.max(1); s.config.height = size.height.max(1); s.surface.configure(&s.device, &s.config); }, _ => {} } }
    fn about_to_wait(&mut self, _el: &ActiveEventLoop) { if let Some(w) = self.window.as_ref() { w.request_redraw(); } }
}

fn install_panic_logger() {
    std::panic::set_hook(Box::new(|info| {
        log::error!("FATAL PANIC: {info}");
        #[cfg(not(target_os = "android"))]
        eprintln!("FATAL PANIC: {info}");
    }));
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Trace));
    install_panic_logger();
    log::info!("Starting native UI activity");
    let event_loop = EventLoop::builder().with_android_app(app).build().expect("create Android event loop");
    if let Err(error) = event_loop.run_app(&mut App::new()) {
        log::error!("Event loop stopped with error: {error}");
    }
}

#[cfg(not(target_os = "android"))]
fn main() {
    install_panic_logger();
    EventLoop::new().expect("create event loop").run_app(&mut App::new()).expect("run event loop");
}
