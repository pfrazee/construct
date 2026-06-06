//! GPU renderer + compositor (spec 0003/0004).
//!
//! Frame flow:
//!   1. Build a vello `Scene` from the [`Stage`]'s current node values.
//!   2. vello rasterizes it into an offscreen Rgba8Unorm texture.
//!   3. Our composite shader draws a fullscreen pass: animated background +
//!      the vello UI layer blended over it. (The hook for global effects.)

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use vello::peniko::{self, Color};
use vello::wgpu;
use vello::{kurbo, AaConfig, AaSupport, Renderer as VelloRenderer, RendererOptions, Scene};
use winit::window::Window;

use crate::stage::Stage;
use crate::text::TextSystem;

/// vello requires Rgba8Unorm with STORAGE_BINDING | TEXTURE_BINDING.
const VELLO_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    resolution: [f32; 2],
    time: f32,
    _pad: f32,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,

    vello: VelloRenderer,
    text: TextSystem,
    ui_view: wgpu::TextureView,

    composite_pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    uniform_buf: wgpu::Buffer,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let surface = instance
            .create_surface(window.clone())
            .expect("failed to create surface");

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
            })
            .await
            .expect("no suitable GPU adapter");

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("dash-device"),
                required_features: wgpu::Features::empty(),
                required_limits: adapter.limits(),
                experimental_features: wgpu::ExperimentalFeatures::default(),
                memory_hints: wgpu::MemoryHints::default(),
                trace: wgpu::Trace::Off,
            })
            .await
            .expect("failed to create device");

        let surface_config = surface
            .get_default_config(&adapter, width, height)
            .expect("surface not supported by adapter");
        surface.configure(&device, &surface_config);

        let vello = VelloRenderer::new(
            &device,
            RendererOptions {
                use_cpu: false,
                num_init_threads: None,
                antialiasing_support: AaSupport::area_only(),
                pipeline_cache: None,
            },
        )
        .expect("failed to create vello renderer");

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("composite"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/composite.wgsl").into()),
        });

        let bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("composite-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("composite-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let composite_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("composite-pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: surface_config.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let ui_view = create_ui_view(&device, width, height);
        let bind_group =
            create_bind_group(&device, &bind_group_layout, &uniform_buf, &ui_view, &sampler);

        Self {
            device,
            queue,
            surface,
            surface_config,
            vello,
            text: TextSystem::new(),
            ui_view,
            composite_pipeline,
            bind_group_layout,
            bind_group,
            sampler,
            uniform_buf,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.surface_config.width, self.surface_config.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface.configure(&self.device, &self.surface_config);

        self.ui_view = create_ui_view(&self.device, width, height);
        self.bind_group = create_bind_group(
            &self.device,
            &self.bind_group_layout,
            &self.uniform_buf,
            &self.ui_view,
            &self.sampler,
        );
    }

    pub fn render(&mut self, stage: &mut Stage, time: f32) {
        let width = self.surface_config.width;
        let height = self.surface_config.height;

        // 1. Build the UI scene from the stage and rasterize offscreen.
        let mut scene = Scene::new();
        build_scene(&mut scene, stage);
        draw_labels(&mut scene, &mut self.text, stage);

        self.vello
            .render_to_texture(
                &self.device,
                &self.queue,
                &scene,
                &self.ui_view,
                &vello::RenderParams {
                    base_color: Color::TRANSPARENT,
                    width,
                    height,
                    antialiasing_method: AaConfig::Area,
                },
            )
            .expect("vello render failed");

        // 2. Composite to the swapchain.
        use wgpu::CurrentSurfaceTexture as Cst;
        let frame = match self.surface.get_current_texture() {
            Cst::Success(f) | Cst::Suboptimal(f) => f,
            _ => {
                self.surface.configure(&self.device, &self.surface_config);
                return;
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let uniforms = Uniforms {
            resolution: [width as f32, height as f32],
            time,
            _pad: 0.0,
        };
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("composite-encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("composite-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.composite_pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }

        self.queue.submit([encoder.finish()]);
        frame.present();
    }
}

fn create_ui_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("vello-ui-target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: VELLO_FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    ui_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("composite-bind-group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(ui_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// Translate the stage's current node values into a vello scene.
fn build_scene(scene: &mut Scene, stage: &mut Stage) {
    use kurbo::{Affine, RoundedRect};

    for b in stage.render_boxes() {
        let half = b.size * 0.5;
        let rect = RoundedRect::new(
            (b.center.x - half.x) as f64,
            (b.center.y - half.y) as f64,
            (b.center.x + half.x) as f64,
            (b.center.y + half.y) as f64,
            b.corner as f64,
        );
        let color = Color::from_rgba8(
            (b.color.x.clamp(0.0, 1.0) * 255.0) as u8,
            (b.color.y.clamp(0.0, 1.0) * 255.0) as u8,
            (b.color.z.clamp(0.0, 1.0) * 255.0) as u8,
            (b.color.w.clamp(0.0, 1.0) * 255.0) as u8,
        );
        scene.fill(peniko::Fill::NonZero, Affine::IDENTITY, color, None, &rect);
    }
}

/// Draw the stage's labels into the scene, centered on each node, honoring the
/// typewriter reveal.
fn draw_labels(scene: &mut Scene, text: &mut TextSystem, stage: &mut Stage) {
    for lbl in stage.render_labels() {
        if lbl.text.is_empty() || lbl.color.w <= 0.001 {
            continue;
        }
        let layout = text.layout(&lbl.text, lbl.font_size, None);
        let w = layout.width();
        let h = layout.height();
        let origin = (
            (lbl.center.x - w * 0.5) as f64,
            (lbl.center.y - h * 0.5) as f64,
        );
        let color = vec4_to_color(lbl.color);
        let max = (lbl.max_glyphs != usize::MAX).then_some(lbl.max_glyphs);
        crate::text::draw(scene, &layout, origin, color, max);
    }
}

fn vec4_to_color(c: glam::Vec4) -> Color {
    Color::from_rgba8(
        (c.x.clamp(0.0, 1.0) * 255.0) as u8,
        (c.y.clamp(0.0, 1.0) * 255.0) as u8,
        (c.z.clamp(0.0, 1.0) * 255.0) as u8,
        (c.w.clamp(0.0, 1.0) * 255.0) as u8,
    )
}
