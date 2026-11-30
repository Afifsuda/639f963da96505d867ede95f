//! Direct WGSL/SDF renderer for all Kamera UI geometry. Text is rasterized into
//! glyphon’s GPU atlas; no widget or native UI toolkit participates in layout.
use crate::{chat_data::Message, input::ChatInput};
use bytemuck::{Pod, Zeroable};
use glyphon::{
    Attrs, Buffer, Cache, Color, FontSystem, Metrics, Resolution, Shaping, SwashCache, TextArea,
    TextAtlas, TextBounds, TextRenderer, Viewport, Wrap,
};

#[repr(C, align(16))]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Shape {
    rect: [f32; 4],
    color: [f32; 4],
    radius: f32,
    pad: [f32; 7],
}

pub struct UiRenderer {
    pipeline: wgpu::RenderPipeline,
    view_buffer: wgpu::Buffer,
    view_group: wgpu::BindGroup,
    shape_buffer: wgpu::Buffer,
    shape_group: wgpu::BindGroup,
    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
}

impl UiRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let view_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kamera-ui-view-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let view_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kamera-ui-view"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kamera-ui-view-group"),
            layout: &view_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view_buffer.as_entire_binding(),
            }],
        });
        let shape_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kamera-ui-shape-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shape_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kamera-ui-shape-instances"),
            size: (std::mem::size_of::<Shape>() * 512) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shape_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kamera-ui-shape-group"),
            layout: &shape_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: shape_buffer.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kamera-native-ui-sdf-wgsl"),
            source: wgpu::ShaderSource::Wgsl(crate::shaders::UI_WGSL.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kamera-ui-sdf-layout"),
            bind_group_layouts: &[&view_layout, &shape_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kamera-ui-sdf-pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });
        let cache = Cache::new(device);
        let viewport = Viewport::new(device, &cache);
        let atlas = TextAtlas::new(device, queue, &cache, format);
        let mut atlas = atlas;
        let text_renderer =
            TextRenderer::new(&mut atlas, device, wgpu::MultisampleState::default(), None);
        Self {
            pipeline,
            view_buffer,
            view_group,
            shape_buffer,
            shape_group,
            font_system: FontSystem::new(),
            swash_cache: SwashCache::new(),
            viewport,
            atlas,
            text_renderer,
        }
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pass: &mut wgpu::RenderPass<'_>,
        width: u32,
        height: u32,
        scale: f32,
        input: &ChatInput,
        messages: &[Message],
        gpu_error: Option<&str>,
        focused: bool,
        scroll_offset: f32,
    ) {
        let w = width as f32;
        let h = height as f32;
        let d = scale.max(1.0);
        queue.write_buffer(
            &self.view_buffer,
            0,
            bytemuck::cast_slice(&[w, h, 0.0f32, 0.0]),
        );
        self.viewport.update(queue, Resolution { width, height });
        let margin = 16.0 * d;
        let composer_h = 52.0 * d;
        let composer_y = h - margin - composer_h;
        let composer_w = (w - 2.0 * margin).min(680.0 * d);
        let composer_x = (w - composer_w) * 0.5;
        let button = 40.0 * d;
        let mut shapes = Vec::new();
        let ink = crate::style::INK;
        let blue = crate::style::BLUE;
        let white = [1.0, 1.0, 1.0, 1.0];
        // Header badge and composer are custom rounded SDF geometry.
        push(
            &mut shapes,
            [margin, margin, 158.0 * d, 34.0 * d],
            white,
            17.0 * d,
        );
        let plus_x = composer_x + 5.0 * d;
        let send_x = composer_x + composer_w - button - 6.0 * d;
        push(
            &mut shapes,
            [composer_x, composer_y, composer_w, composer_h],
            white,
            composer_h * 0.5,
        );
        push(
            &mut shapes,
            [
                plus_x,
                composer_y + (composer_h - button) * 0.5,
                button,
                button,
            ],
            [250.0 / 255.0, 251.0 / 255.0, 253.0 / 255.0, 1.0],
            button * 0.5,
        );
        push(
            &mut shapes,
            [
                send_x,
                composer_y + (composer_h - button) * 0.5,
                button,
                button,
            ],
            blue,
            button * 0.5,
        );
        if gpu_error.is_some() {
            push(
                &mut shapes,
                [margin, 54.0 * d, w - margin * 2.0, 35.0 * d],
                [1.0, 0.92, 0.92, 1.0],
                8.0 * d,
            );
        }
        // Reflow messages against the current physical viewport, newest at the bottom.
        let chat_bottom = composer_y - 14.0 * d;
        let chat_top = 56.0 * d + if gpu_error.is_some() { 42.0 * d } else { 0.0 };
        let max_bubble = (w - 2.0 * margin).min(560.0 * d);
        let text_w = crate::glyph_atlas::max_text_width(max_bubble - 28.0 * d).max(64.0 * d);
        let mut buffers: Vec<Buffer> = Vec::new();
        let mut positions: Vec<(f32, f32, bool)> = Vec::new();
        let mut cursor_y = chat_bottom - 6.0 * d + scroll_offset;
        for msg in messages.iter().rev() {
            let mut buf = Buffer::new(&mut self.font_system, Metrics::new(15.0 * d, 20.0 * d));
            buf.set_size(&mut self.font_system, Some(text_w), None);
            buf.set_wrap(&mut self.font_system, Wrap::WordOrGlyph);
            buf.set_text(
                &mut self.font_system,
                &msg.text,
                Attrs::new(),
                Shaping::Advanced,
            );
            buf.shape_until_scroll(&mut self.font_system, false);
            let (text_h, text_natural_w) = buf
                .layout_runs()
                .fold((0.0f32, 0.0f32), |(height, width), run| {
                    (height + run.line_height, width.max(run.line_w))
                });
            let text_h = text_h.max(20.0 * d);
            let bubble_h = text_h + 20.0 * d;
            let bubble_w = (text_natural_w + 28.0 * d).clamp(100.0 * d, max_bubble);
            let x = if msg.mine {
                w - margin - bubble_w
            } else {
                margin
            };
            cursor_y -= bubble_h;
            if cursor_y < chat_top {
                break;
            }
            if cursor_y + bubble_h > chat_bottom {
                cursor_y -= 10.0 * d;
                continue;
            }
            push(
                &mut shapes,
                [x, cursor_y, bubble_w, bubble_h],
                if msg.mine { blue } else { white },
                16.0 * d,
            );
            buffers.push(buf);
            positions.push((x + 14.0 * d, cursor_y + 10.0 * d, msg.mine));
            cursor_y -= 10.0 * d;
        }
        // Font shaping buffers are kept alive while glyphon prepares the atlas.
        let mut areas = Vec::new();
        for (buf, (x, y, mine)) in buffers.iter().zip(positions.iter()) {
            areas.push(TextArea {
                buffer: buf,
                left: *x,
                top: *y,
                scale: 1.0,
                bounds: TextBounds {
                    left: 0,
                    top: chat_top as i32,
                    right: w as i32,
                    bottom: chat_bottom as i32,
                },
                default_color: if *mine {
                    Color::rgb(255, 255, 255)
                } else {
                    Color::rgb(25, 35, 53)
                },
                custom_glyphs: &[],
            });
        }
        let mut labels = Vec::new();
        let header = format!("Kamera  {} MSG", messages.len());
        let mut label_specs = vec![
            (
                header.as_str(),
                margin + 12.0 * d,
                margin + 8.0 * d,
                ink,
                15.0,
            ),
            ("＋", plus_x + 12.0 * d, composer_y + 11.0 * d, ink, 20.0),
            ("➤", send_x + 12.0 * d, composer_y + 10.0 * d, white, 20.0),
        ];
        if gpu_error.is_some() {
            label_specs.push((
                "GPU error (copied to clipboard)",
                margin + 10.0 * d,
                58.0 * d,
                [0.63, 0.08, 0.08, 1.0],
                13.0,
            ));
        }
        for (text, x, y, color, size) in label_specs {
            let mut buf = Buffer::new(
                &mut self.font_system,
                Metrics::new(size * d, size * d * 1.35),
            );
            buf.set_size(&mut self.font_system, Some(170.0 * d), Some(34.0 * d));
            buf.set_text(&mut self.font_system, text, Attrs::new(), Shaping::Advanced);
            buf.shape_until_scroll(&mut self.font_system, false);
            labels.push((buf, x, y, color));
        }
        let mut draft = Buffer::new(&mut self.font_system, Metrics::new(15.0 * d, 20.0 * d));
        draft.set_size(
            &mut self.font_system,
            Some((composer_w - button - 72.0 * d).max(40.0 * d)),
            Some(30.0 * d),
        );
        draft.set_text(
            &mut self.font_system,
            if input.draft.is_empty() {
                "Ketik pesan..."
            } else {
                &input.draft
            },
            Attrs::new(),
            Shaping::Advanced,
        );
        draft.shape_until_scroll(&mut self.font_system, false);
        labels.push((
            draft,
            composer_x + button + 22.0 * d,
            composer_y + 16.0 * d,
            if input.draft.is_empty() {
                [0.46, 0.50, 0.56, 1.0]
            } else {
                ink
            },
        ));
        if focused {
            let cx = (composer_x
                + button
                + 22.0 * d
                + 12.0 * d
                + input.draft.chars().count() as f32 * 8.0 * d)
                .min(send_x - 5.0 * d);
            push(
                &mut shapes,
                [cx, composer_y + 15.0 * d, 1.5 * d, 22.0 * d],
                blue,
                1.0 * d,
            );
        }
        let label_areas = labels.iter().map(|(buffer, x, y, color)| TextArea {
            buffer,
            left: *x,
            top: *y,
            scale: 1.0,
            bounds: TextBounds {
                left: 0,
                top: 0,
                right: w as i32,
                bottom: h as i32,
            },
            default_color: Color::rgba(
                (color[0] * 255.0) as u8,
                (color[1] * 255.0) as u8,
                (color[2] * 255.0) as u8,
                (color[3] * 255.0) as u8,
            ),
            custom_glyphs: &[],
        });
        areas.extend(label_areas);
        let _ = self.text_renderer.prepare(
            device,
            queue,
            &mut self.font_system,
            &mut self.atlas,
            &mut self.viewport,
            areas,
            &mut self.swash_cache,
        );
        queue.write_buffer(&self.shape_buffer, 0, bytemuck::cast_slice(&shapes));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.view_group, &[]);
        pass.set_bind_group(1, &self.shape_group, &[]);
        pass.draw(0..6, 0..shapes.len() as u32);
        let _ = self.text_renderer.render(&self.atlas, &self.viewport, pass);
        self.atlas.trim();
    }
}

fn push(out: &mut Vec<Shape>, rect: [f32; 4], color: [f32; 4], radius: f32) {
    out.push(Shape {
        rect,
        color,
        radius,
        pad: [0.0; 7],
    });
}
