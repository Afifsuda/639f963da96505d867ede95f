//! Kamera's rounded UI surfaces are evaluated directly in a WGSL fragment shader.
pub const UI_WGSL: &str = r#"
struct View { size: vec2<f32>, _pad: vec2<f32> };
@group(0) @binding(0) var<uniform> view: View;
struct Instance { rect: vec4<f32>, color: vec4<f32>, radius: f32, _pad: vec3<f32> };
@group(1) @binding(0) var<storage, read> shapes: array<Instance>;
struct Out { @builtin(position) pos: vec4<f32>, @location(0) local: vec2<f32>, @location(1) size: vec2<f32>, @location(2) color: vec4<f32>, @location(3) radius: f32 };
@vertex fn vs_main(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> Out {
    let corners = array<vec2<f32>, 6>(vec2(0.0,0.0),vec2(1.0,0.0),vec2(0.0,1.0),vec2(0.0,1.0),vec2(1.0,0.0),vec2(1.0,1.0));
    let s = shapes[ii]; let uv = corners[vi]; let pixel = s.rect.xy + uv * s.rect.zw;
    var o: Out; o.pos = vec4(pixel.x / view.size.x * 2.0 - 1.0, 1.0 - pixel.y / view.size.y * 2.0, 0.0, 1.0);
    o.local = uv * s.rect.zw; o.size = s.rect.zw; o.color = s.color; o.radius = s.radius; return o;
}
fn rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p - b * 0.5) - (b * 0.5 - vec2(r));
    return length(max(q, vec2(0.0))) + min(max(q.x,q.y),0.0) - r;
}
@fragment fn fs_main(i: Out) -> @location(0) vec4<f32> {
    let d = rounded_box(i.local, i.size, min(i.radius,min(i.size.x,i.size.y)*0.5));
    let aa = max(fwidth(d),0.65); let alpha = 1.0-smoothstep(-aa,aa,d);
    return vec4(i.color.rgb, i.color.a*alpha);
}
"#;
