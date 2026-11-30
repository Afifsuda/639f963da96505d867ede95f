//! Native WGSL backdrop port for the WebGL SDF capsule pass.
//! Text and ordinary rounded shapes use egui-wgpu's native GPU pipelines.
use wgpu::util::DeviceExt;

pub const CHAT_CORNER_RADIUS: u8 = 18;
pub const COMPOSER_CORNER_RADIUS: u8 = 25;
pub const SELECTION_ALPHA: u8 = 85;

const CAPSULE_WGSL: &str = r#"
struct Viewport { values: vec4<f32> };
@group(0) @binding(0) var<uniform> viewport: Viewport;

struct VertexOut { @builtin(position) position: vec4<f32> };

@vertex fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var out: VertexOut;
    out.position = vec4<f32>(p[index], 0.0, 1.0);
    return out;
}

fn sd_capsule(p: vec2<f32>, half_segment: f32, radius: f32) -> f32 {
    let q = vec2<f32>(max(abs(p.x) - half_segment, 0.0), p.y);
    return length(q) - radius;
}

@fragment fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let size = viewport.values.xy;
    let ppp = max(viewport.values.z, 1.0);
    let center = vec2<f32>(size.x * 0.5, size.y - 41.0 * ppp);
    let radius = 25.0 * ppp;
    let half_segment = max(min(size.x * 0.5 - 0.018 * size.y - radius, 0.34 * size.y), 0.0);
    let d = sd_capsule(frag.xy - center, half_segment, radius);
    let aa = max(fwidth(d), 0.75);
    let fill = 1.0 - smoothstep(-aa, aa, d);
    let shadow_d = sd_capsule(frag.xy - center + vec2<f32>(0.0, 3.0 * ppp), half_segment, radius);
    let shadow = exp(-max(shadow_d, 0.0) / (8.0 * ppp)) * 0.12;
    let page = vec3<f32>(244.0, 246.0, 249.0) / 255.0;
    let capsule = vec3<f32>(1.0, 1.0, 1.0);
    let color = mix(page, capsule, fill) + vec3<f32>(0.059, 0.09, 0.165) * shadow * (1.0 - fill);
    return vec4<f32>(color, 1.0);
}
"#;

pub struct Backdrop {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
}

impl Backdrop {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kamera-backdrop-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kamera-backdrop-viewport"),
            contents: bytemuck::cast_slice(&[0.0f32; 4]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kamera-backdrop-bind-group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kamera-capsule-sdf"),
            source: wgpu::ShaderSource::Wgsl(CAPSULE_WGSL.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kamera-backdrop-pipeline-layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kamera-capsule-sdf-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview: None,
            cache: None,
        });
        Self {
            pipeline,
            bind_group,
            uniform,
        }
    }

    pub fn prepare(&self, queue: &wgpu::Queue, width: u32, height: u32, scale: f32) {
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::cast_slice(&[width as f32, height as f32, scale, 0.0]),
        );
    }

    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

pub fn selection_rgba() -> [u8; 4] {
    [37, 99, 235, SELECTION_ALPHA]
}
