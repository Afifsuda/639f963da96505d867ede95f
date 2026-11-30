//! Native Rust + GPU chat app. No HTML, CSS, JavaScript, or WebView.
mod chat_data;
mod engine;
mod glyph_atlas;
mod input;
mod renderer;
mod scroll;
mod shaders;
mod style;

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    engine::run_android(app);
}

#[cfg(not(target_os = "android"))]
fn main() {
    engine::run_desktop();
}
