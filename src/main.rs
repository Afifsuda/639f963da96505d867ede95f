//! Native chat UI rendered by wgpu + egui. No WebView.
use std::sync::Arc;
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use egui_wgpu::{Renderer, ScreenDescriptor};
use egui_winit::State as EguiWinit;
use winit::{application::ApplicationHandler, event::WindowEvent, event_loop::{ActiveEventLoop, EventLoop}, window::{Window, WindowId}};
#[cfg(target_os = "android")]
use winit::platform::android::{activity::AndroidApp, EventLoopBuilderExtAndroid};

struct Message { mine: bool, text: String }
struct App { window: Option<Arc<Window>>, state: Option<State>, input: String, messages: Vec<Message> }
struct State { surface: wgpu::Surface<'static>, device: wgpu::Device, queue: wgpu::Queue, config: wgpu::SurfaceConfiguration, ctx: egui::Context, egui: EguiWinit, renderer: Renderer }
impl App { fn new() -> Self { let data = [
    (false,"Ini pesan riwayat lama di bagian paling atas buat tes scroll panjang 📜"),
    (true,"Oke sip, coba kita isi 120 bubble chat sekaligus pakai rendering native Rust!"),
    (false,"Bubble otomatis menyesuaikan lebar teks pendek maupun panjang, termasuk kata tanpa spasi."),
    (true,"Teks panjang tetap wrap rapi dan tidak meluber keluar layar."),
    (false,"Scroll chat mendukung sentuhan dan bisa digeser dengan halus ⚡"),
    (true,"UI ini dirender native dengan wgpu dan egui; tidak memakai WebView 🦀"),
    (false,"Coba kirim pesan lewat kolom di bawah ini ✨"),
]; Self { window:None,state:None,input:String::new(),messages:data.iter().map(|(mine,text)|Message{mine:*mine,text:(*text).into()}).collect() } }
fn ui(&mut self,ctx:&egui::Context){ egui::CentralPanel::default().frame(Frame::new().fill(Color32::from_rgb(244,246,249)).inner_margin(Margin::same(14))).show(ctx,|ui|{
    ui.horizontal(|ui| { ui.label(RichText::new("●").color(Color32::from_rgb(39,120,235)).size(18.0)); ui.heading("Chat"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(RichText::new("native Rust").small().color(Color32::GRAY));}); });
    ui.separator();
    egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false,false]).max_height((ui.available_height()-72.0).max(100.0)).show(ui,|ui|{
        for msg in &self.messages { ui.horizontal(|ui| { if msg.mine { ui.with_layout(egui::Layout::right_to_left(egui::Align::Min),|ui| { ui.add_sized([ui.available_width().min(330.0),0.0],egui::Label::new(RichText::new(&msg.text).color(Color32::WHITE)).wrap()); }); } else { Frame::new().fill(Color32::WHITE).corner_radius(CornerRadius::same(18)).stroke(Stroke::new(0.5,Color32::from_gray(228))).inner_margin(Margin::symmetric(13,10)).show(ui,|ui|{ui.set_max_width(330.0);ui.label(RichText::new(&msg.text).color(Color32::from_rgb(30,41,59)));}); } }); ui.add_space(9.0); }
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| { let width=ui.available_width(); let response=ui.add_sized([width-54.0,46.0],egui::TextEdit::singleline(&mut self.input).hint_text("Ketik pesan...").desired_width(width-54.0)); let send=ui.add_sized([46.0,46.0],egui::Button::new(RichText::new("➤").size(20.0).color(Color32::WHITE)).fill(Color32::from_rgb(37,99,235)).corner_radius(24)); if send.clicked() || (response.lost_focus() && ui.input(|i|i.key_pressed(egui::Key::Enter))) { let text=self.input.trim().to_owned(); if !text.is_empty(){self.messages.push(Message{mine:true,text});self.input.clear();} } });
}); }
fn render(&mut self){let (Some(w),Some(s))=(self.window.as_ref(),self.state.as_mut()) else{return}; let raw=s.egui.take_egui_input(w); let output=s.ctx.run(raw,|ctx|self.ui(ctx)); s.egui.handle_platform_output(w,output.platform_output); for (id,delta) in &output.textures_delta.set{s.renderer.update_texture(&s.device,&s.queue,*id,delta);} let jobs=s.ctx.tessellate(output.shapes,output.pixels_per_point); let size=w.inner_size(); let desc=ScreenDescriptor{size_in_pixels:[size.width,size.height],pixels_per_point:output.pixels_per_point}; let frame=match s.surface.get_current_texture(){Ok(f)=>f,Err(e)=>{log::error!("surface: {e}");return}}; let view=frame.texture.create_view(&Default::default()); let mut encoder=s.device.create_command_encoder(&Default::default()); s.renderer.update_buffers(&s.device,&s.queue,&mut encoder,&jobs,&desc); {let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("chat-ui"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&view,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::WHITE),store:wgpu::StoreOp::Store}})],depth_stencil_attachment:None,occlusion_query_set:None,timestamp_writes:None}); s.renderer.render(&mut pass.forget_lifetime(),&jobs,&desc);} s.queue.submit(Some(encoder.finish()));frame.present();for id in &output.textures_delta.free{s.renderer.free_texture(id);} }
}
impl ApplicationHandler for App {
 fn resumed(&mut self,el:&ActiveEventLoop){if self.window.is_some(){return} let w=match el.create_window(Window::default_attributes().with_title("Chat")){Ok(w)=>Arc::new(w),Err(e)=>{log::error!("window: {e}");return}}; let instance=wgpu::Instance::default();let surface=match instance.create_surface(w.clone()){Ok(x)=>x,Err(e)=>{log::error!("surface: {e}");return}};let adapter=match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions{power_preference:wgpu::PowerPreference::HighPerformance,compatible_surface:Some(&surface),force_fallback_adapter:false})){Some(a)=>a,None=>{log::error!("No compatible GPU adapter");return}};let(device,queue)=match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default(),None)){Ok(x)=>x,Err(e)=>{log::error!("device: {e}");return}};let size=w.inner_size();let caps=surface.get_capabilities(&adapter);let config=wgpu::SurfaceConfiguration{usage:wgpu::TextureUsages::RENDER_ATTACHMENT,format:caps.formats[0],width:size.width.max(1),height:size.height.max(1),present_mode:wgpu::PresentMode::Fifo,alpha_mode:caps.alpha_modes[0],view_formats:vec![],desired_maximum_frame_latency:2};surface.configure(&device,&config);let ctx=egui::Context::default();let egui=EguiWinit::new(ctx.clone(),egui::ViewportId::ROOT,w.as_ref(),Some(w.scale_factor() as f32),None,Some(2048));let renderer=Renderer::new(&device,config.format,None,1,false);self.state=Some(State{surface,device,queue,config,ctx,egui,renderer});self.window=Some(w.clone());w.request_redraw();}
 fn window_event(&mut self,el:&ActiveEventLoop,id:WindowId,event:WindowEvent){if let(Some(w),Some(s))=(self.window.as_ref(),self.state.as_mut()){let response=s.egui.on_window_event(w,&event);if response.repaint{w.request_redraw();}} match event{WindowEvent::CloseRequested=>el.exit(),WindowEvent::RedrawRequested=>self.render(),WindowEvent::Resized(sz)=>if let Some(s)=self.state.as_mut(){s.config.width=sz.width.max(1);s.config.height=sz.height.max(1);s.surface.configure(&s.device,&s.config);},_=>{}}let _=id;}
 fn about_to_wait(&mut self,_:&ActiveEventLoop){if let Some(w)=&self.window{w.request_redraw();}}
}
#[cfg(target_os="android")] #[no_mangle] fn android_main(app:AndroidApp){android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Trace));let event=EventLoop::builder().with_android_app(app).build().expect("event loop");let _=event.run_app(&mut App::new());}
#[cfg(not(target_os="android"))] fn main(){EventLoop::new().expect("event loop").run_app(&mut App::new()).expect("run");}
