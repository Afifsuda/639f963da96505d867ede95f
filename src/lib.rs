mod gizmo;
mod hdr;
mod math;
mod rhi;
mod scene;
mod storage;
mod ui;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use math::{multiply_mat4, perspective_mat4, OrbitCamera};
use rhi::{RenderBackend, SkyUniforms, UiRectUniform};
use scene::SceneController;
use storage::{SavedCamera, SavedScene, SceneStorage};
use ui::UiOverlay;
use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

#[cfg(target_os = "android")]
use winit::platform::android::activity::AndroidApp;
#[cfg(target_os = "android")]
use winit::platform::android::EventLoopBuilderExtAndroid;

struct AppState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    backend: RenderBackend,
    camera: OrbitCamera,
    scene: SceneController,
    ui: UiOverlay,
    storage: SceneStorage,
    proj: [f32; 16],
    aspect: f32,
    tan_half_fov: f32,
    touches: HashMap<u64, [f32; 2]>,
    touch_start: Option<[f32; 2]>,
    touch_start_time: Option<Instant>,
    touch_dragging_gizmo: bool,
    touch_moved: bool,
    last_save: Instant,
}

impl AppState {
    fn new(window: Arc<Window>, data_dir: std::path::PathBuf) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).expect("create_surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .expect("request_adapter");

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults(),
                memory_hints: Default::default(),
            },
            None,
        ))
        .expect("request_device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let backend = RenderBackend::new(device, queue, config);
        let mut camera = OrbitCamera::default();
        let mut scene = SceneController::new(&backend);
        let mut storage = SceneStorage::new(data_dir);

        if let Some(saved) = storage.load() {
            camera.radius = saved.camera.radius;
            camera.yaw = saved.camera.yaw;
            camera.pitch = saved.camera.pitch;
            camera.tx = saved.camera.target[0];
            camera.ty = saved.camera.target[1];
            camera.tz = saved.camera.target[2];
            for item in saved.objects {
                if let Some(obj) = scene.objects.iter_mut().find(|o| o.id == item.id) {
                    obj.pos = item.transform.position;
                    obj.rot = item.transform.rotation_matrix;
                    obj.scale = item.transform.scale;
                } else {
                    scene.spawn_object(&backend, &item.obj_type, Some(item.id));
                    if let Some(obj) = scene.objects.last_mut() {
                        obj.pos = item.transform.position;
                        obj.rot = item.transform.rotation_matrix;
                        obj.scale = item.transform.scale;
                    }
                }
            }
        }

        let tan_half_fov = (std::f32::consts::PI / 8.0).tan();
        let aspect = (size.width.max(1) as f32) / (size.height.max(1) as f32);
        let proj = perspective_mat4(tan_half_fov, aspect, 0.1, 100.0);

        Self {
            window,
            surface,
            backend,
            camera,
            scene,
            ui: UiOverlay::default(),
            storage,
            proj,
            aspect,
            tan_half_fov,
            touches: HashMap::new(),
            touch_start: None,
            touch_start_time: None,
            touch_dragging_gizmo: false,
            touch_moved: false,
            last_save: Instant::now(),
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.backend.resize(width, height);
        self.surface.configure(&self.backend.device, &self.backend.config);
        self.aspect = width as f32 / height as f32;
        self.proj = perspective_mat4(self.tan_half_fov, self.aspect, 0.1, 100.0);
    }

    fn screen_to_ndc(&self, x: f32, y: f32) -> (f32, f32) {
        let w = self.backend.config.width as f32;
        let h = self.backend.config.height as f32;
        ((x / w) * 2.0 - 1.0, 1.0 - (y / h) * 2.0)
    }

    fn handle_touch(&mut self, touch: Touch) {
        let x = touch.location.x as f32;
        let y = touch.location.y as f32;
        let sw = self.backend.config.width as f32;

        match touch.phase {
            TouchPhase::Started => {
                if self.touches.is_empty() {
                    if let Some(mode) = self.ui.hit_test_toolbar(x, y, sw) {
                        self.scene.mode = mode;
                        self.scene.release_gizmo();
                        return;
                    }
                    if let Some(spawn_type) = self.ui.hit_test_popup(x, y, sw) {
                        self.scene.spawn_object(&self.backend, spawn_type, None);
                        return;
                    }
                    self.ui.popup_open = false;
                    self.touch_start = Some([x, y]);
                    self.touch_start_time = Some(Instant::now());
                    self.touch_moved = false;

                    let (nx, ny) = self.screen_to_ndc(x, y);
                    let ray = self.camera.get_world_ray(nx, ny, self.aspect, self.tan_half_fov);
                    self.touch_dragging_gizmo = self.scene.try_pick_gizmo(&ray, &self.camera.basis);
                } else {
                    self.scene.release_gizmo();
                    self.touch_dragging_gizmo = false;
                }
                self.touches.insert(touch.id, [x, y]);
            }
            TouchPhase::Moved => {
                if self.touches.len() == 1 {
                    if let Some(&[px, py]) = self.touches.get(&touch.id) {
                        let dx = x - px;
                        let dy = y - py;
                        if let Some([sx, sy]) = self.touch_start {
                            if ((x - sx).powi(2) + (y - sy).powi(2)).sqrt() > 8.0 {
                                self.touch_moved = true;
                            }
                        }
                        if self.touch_dragging_gizmo {
                            let (nx, ny) = self.screen_to_ndc(x, y);
                            let ray = self.camera.get_world_ray(nx, ny, self.aspect, self.tan_half_fov);
                            self.scene.drag_gizmo(&ray);
                        } else if self.touch_moved {
                            self.camera.orbit(dx, dy);
                        }
                    }
                } else if self.touches.len() >= 2 {
                    let keys: Vec<u64> = self.touches.keys().copied().collect();
                    if keys.len() >= 2 {
                        let p0 = self.touches[&keys[0]];
                        let p1 = self.touches[&keys[1]];
                        let old_mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5];
                        let old_dist = ((p0[0] - p1[0]).powi(2) + (p0[1] - p1[1]).powi(2)).sqrt();

                        self.touches.insert(touch.id, [x, y]);
                        let n0 = self.touches[&keys[0]];
                        let n1 = self.touches[&keys[1]];
                        let new_mid = [(n0[0] + n1[0]) * 0.5, (n0[1] + n1[1]) * 0.5];
                        let new_dist = ((n0[0] - n1[0]).powi(2) + (n0[1] - n1[1]).powi(2)).sqrt();

                        self.camera.pan(new_mid[0] - old_mid[0], new_mid[1] - old_mid[1]);
                        self.camera.zoom(old_dist - new_dist);
                        return;
                    }
                }
                self.touches.insert(touch.id, [x, y]);
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.touches.remove(&touch.id);
                if self.touches.is_empty() {
                    if self.touch_dragging_gizmo {
                        self.scene.release_gizmo();
                        self.touch_dragging_gizmo = false;
                    } else if !self.touch_moved {
                        if let Some(t0) = self.touch_start_time {
                            if t0.elapsed() >= Duration::from_millis(450) {
                                self.ui.popup_open = true;
                                self.ui.popup_pos = [x, y];
                            } else {
                                let (nx, ny) = self.screen_to_ndc(x, y);
                                let ray = self.camera.get_world_ray(nx, ny, self.aspect, self.tan_half_fov);
                                self.scene.select_at_ray(&ray);
                            }
                        }
                    }
                    self.touch_start = None;
                    self.touch_start_time = None;
                }
            }
        }
    }

    fn render(&mut self) {
        if self.last_save.elapsed() >= Duration::from_secs(20) {
            self.last_save = Instant::now();
            let saved = SavedScene {
                schema: "viewport-3d-scene".into(),
                version: 1,
                camera: SavedCamera {
                    radius: self.camera.radius,
                    yaw: self.camera.yaw,
                    pitch: self.camera.pitch,
                    target: [self.camera.tx, self.camera.ty, self.camera.tz],
                },
                selected_id: self.scene.selected_idx.map(|i| self.scene.objects[i].id.clone()),
                objects: self.scene.to_saved_objects(),
            };
            self.storage.save(&saved);
        }

        let view = self.camera.get_view_matrix();
        let vp = multiply_mat4(&self.proj, &view);
        self.scene.update_gizmo_basis(self.camera.eye);

        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(_) => {
                self.surface.configure(&self.backend.device, &self.backend.config);
                return;
            }
        };
        let view_tex = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.backend.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame_encoder"),
        });

        let sky_u = SkyUniforms {
            cam_right: self.camera.basis.right,
            tan_half_fov: self.tan_half_fov,
            cam_up: self.camera.basis.up,
            aspect: self.aspect,
            cam_forward: self.camera.basis.forward,
            use_hdr: if self.backend.hdr_tex_bg.is_some() { 1 } else { 0 },
            sky_top: [0.36, 0.56, 0.78],
            exposure: 1.0,
            horizon_white: [0.94, 0.96, 0.98],
            _pad: 0.0,
        };
        let sky_buf = self.backend.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sky_ubuf"),
            contents: bytemuck::bytes_of(&sky_u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sky_bg = self.backend.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky_ubg"),
            layout: &self.backend.sky_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: sky_buf.as_entire_binding() }],
        });

        let mut mesh_bgs = Vec::new();
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view_tex,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.backend.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            rpass.set_pipeline(&self.backend.sky_pipeline);
            rpass.set_bind_group(0, &sky_bg, &[]);
            rpass.set_bind_group(1, self.backend.hdr_tex_bg.as_ref().unwrap_or(&self.backend.default_tex_bg), &[]);
            rpass.draw(0..4, 0..1);

            self.scene.draw_mesh_pass(&mut rpass, &self.backend, &vp, &mut mesh_bgs);
        }

        let mut gizmo_bgs = Vec::new();
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gizmo_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view_tex,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.backend.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            self.scene.draw_gizmo_pass(&mut rpass, &self.backend, &vp, &mut gizmo_bgs);
        }

        let sw = self.backend.config.width as f32;
        let sh = self.backend.config.height as f32;
        let ui_buttons = self.ui.toolbar_buttons(sw);
        let mut ui_bgs = Vec::with_capacity(ui_buttons.len());
        for b in &ui_buttons {
            let u = UiRectUniform {
                rect: [b.x, b.y, b.w, b.h],
                screen: [sw, sh],
                radius: b.radius,
                mode: 0,
                color: b.color,
            };
            let buf = self.backend.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ui_ubuf"),
                contents: bytemuck::bytes_of(&u),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            ui_bgs.push(self.backend.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ui_ubg"),
                layout: &self.backend.ui_bgl,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }],
            }));
        }

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view_tex,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            rpass.set_pipeline(&self.backend.ui_pipeline);
            for bg in &ui_bgs {
                rpass.set_bind_group(0, bg, &[]);
                rpass.draw(0..4, 0..1);
            }
        }

        self.backend.queue.submit(Some(encoder.finish()));
        frame.present();
    }
}

struct App {
    state: Option<AppState>,
    data_dir: std::path::PathBuf,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            let window = Arc::new(
                event_loop
                    .create_window(Window::default_attributes().with_title("Viewport 3D"))
                    .expect("create_window"),
            );
            self.state = Some(AppState::new(window, self.data_dir.clone()));
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = &mut self.state else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::Touch(touch) => state.handle_touch(touch),
            WindowEvent::RedrawRequested => {
                state.render();
                state.window.request_redraw();
            }
            _ => {}
        }
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    let data_dir = app.internal_data_path().unwrap_or_else(|| std::path::PathBuf::from("/data/local/tmp"));
    let event_loop = EventLoop::builder()
        .with_android_app(app)
        .build()
        .expect("event_loop");
    let mut runner = App { state: None, data_dir };
    let _ = event_loop.run_app(&mut runner);
}
