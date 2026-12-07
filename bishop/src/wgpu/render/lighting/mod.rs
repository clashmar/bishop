//! Fixed fullscreen lighting passes for the WGPU backend.

use bytemuck::{Pod, Zeroable};
use super::fullscreen_quad::FullscreenQuadRenderer;
use super::render_target::BishopRenderTarget;
use crate::material::{
    AmbientPassParams, EmissionPassParams, LightPassGeometry, LightPassParams,
};
use crate::types::Rect;
use occlusion::OcclusionMaskRenderer;

mod area;
mod directional;
mod occlusion;
mod point;
mod spot;
#[cfg(test)]
mod tests;

const FULLSCREEN_QUAD_CAMERA_SIZE: (f32, f32) = (1.0, 1.0);
const SOFT_SHADOW_VISIBILITY: &str = include_str!("../shaders/soft_shadow_visibility.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AmbientUniforms {
    color: [f32; 4],
    settings: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct EmissionUniforms {
    color: [f32; 4],
    settings: [f32; 4],
    resolution: [f32; 4],
    pixel_grid_origin: [f32; 4],
}

struct PassPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    uniform_bind_group: wgpu::BindGroup,
    texture_bind_group_layout: wgpu::BindGroupLayout,
}

impl PassPipeline {
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        camera_layout: &wgpu::BindGroupLayout,
        uniform_size: u64,
        label: &'static str,
        fragment_source: String,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(fragment_source.into()),
        });
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: uniform_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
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
        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let texture_bind_group_layout = device.create_bind_group_layout(
            &wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            },
        );
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[camera_layout, &uniform_layout, &texture_bind_group_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[FullscreenQuadRenderer::vertex_layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self {
            pipeline,
            uniform_buffer,
            uniform_bind_group,
            texture_bind_group_layout,
        }
    }

    fn create_texture_bind_group(
        &self,
        device: &wgpu::Device,
        source: &BishopRenderTarget,
        secondary_source: &BishopRenderTarget,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lighting_pass_source"),
            layout: &self.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source.sample_view()),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(source.sampler()),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(secondary_source.sample_view()),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(secondary_source.sampler()),
                },
            ],
        })
    }

    fn draw(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        quad: &FullscreenQuadRenderer,
        source: &BishopRenderTarget,
        secondary_source: &BishopRenderTarget,
        destination: &BishopRenderTarget,
    ) {
        let texture_group = self.create_texture_bind_group(device, source, secondary_source);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lighting_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: destination.render_view(),
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        quad.update_camera(
            queue,
            FULLSCREEN_QUAD_CAMERA_SIZE.0,
            FULLSCREEN_QUAD_CAMERA_SIZE.1,
        );
        pass.set_pipeline(&self.pipeline);
        quad.prepare_pass(&mut pass);
        pass.set_bind_group(1, &self.uniform_bind_group, &[]);
        pass.set_bind_group(2, &texture_group, &[]);
        quad.draw(&mut pass);
    }
}

pub(crate) struct LightingRenderer {
    ambient: PassPipeline,
    point: point::PointLightPass,
    spot: spot::SpotLightPass,
    directional: directional::DirectionalLightPass,
    area: area::AreaLightPass,
    emission: PassPipeline,
    composite: PassPipeline,
    occlusion: OcclusionMaskRenderer,
}

impl LightingRenderer {
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        quad: &FullscreenQuadRenderer,
    ) -> Self {
        let vertex = include_str!("../shaders/vertex.wgsl");
        let ambient = PassPipeline::new(
            device,
            format,
            quad.camera_bind_group_layout(),
            std::mem::size_of::<AmbientUniforms>() as u64,
            "room_ambient_pass",
            format!("{vertex}\n{}", include_str!("../shaders/room_ambient.wgsl")),
        );
        let point = point::PointLightPass::new(device, format, quad.camera_bind_group_layout());
        let spot = spot::SpotLightPass::new(device, format, quad.camera_bind_group_layout());
        let directional = directional::DirectionalLightPass::new(device, format, quad.camera_bind_group_layout());
        let area = area::AreaLightPass::new(device, format, quad.camera_bind_group_layout());
        let emission = PassPipeline::new(
            device,
            format,
            quad.camera_bind_group_layout(),
            std::mem::size_of::<EmissionUniforms>() as u64,
            "sprite_emission_pass",
            format!("{vertex}\n{}", include_str!("../shaders/emission.wgsl")),
        );
        let composite = PassPipeline::new(
            device,
            format,
            quad.camera_bind_group_layout(),
            std::mem::size_of::<AmbientUniforms>() as u64,
            "room_lighting_composite_pass",
            format!("{vertex}\n{}", include_str!("../shaders/room_lighting_composite.wgsl")),
        );
        let occlusion = OcclusionMaskRenderer::new(
            device,
            format,
            quad.camera_bind_group_layout(),
        );
        Self { ambient, point, spot, directional, area, emission, composite, occlusion }
    }

    pub(crate) fn ambient(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        quad: &FullscreenQuadRenderer,
        source: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        params: AmbientPassParams,
    ) {
        let uniforms = AmbientUniforms {
            color: [params.color[0], params.color[1], params.color[2], 1.0],
            settings: [params.darkness.clamp(0.0, 1.0), params.exposure.max(0.0), 0.0, 0.0],
        };
        queue.write_buffer(&self.ambient.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        self.ambient.draw(device, queue, encoder, quad, source, source, destination);
    }

    pub(crate) fn visibility_mask(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        quad: &FullscreenQuadRenderer,
        occluders: &BishopRenderTarget,
        previous_visibility: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        geometry: LightPassGeometry,
        occluder_bounds: Option<Rect>,
        pixel_grid_cull_padding: f32,
        shadow_fade_strength: f32,
        occlusion: f32,
        self_shadow_receiver: bool,
    ) {
        self.occlusion.render(
            device,
            queue,
            encoder,
            quad,
            occluders,
            previous_visibility,
            destination,
            geometry,
            occluder_bounds,
            pixel_grid_cull_padding,
            shadow_fade_strength,
            occlusion,
            self_shadow_receiver,
        );
    }

    pub(crate) fn direct(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        quad: &FullscreenQuadRenderer,
        source: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        visibility_mask: Option<&BishopRenderTarget>,
        params: LightPassParams,
    ) {
        match params.geometry {
            LightPassGeometry::Point { .. } => self.point.render(
                device,
                queue,
                encoder,
                quad,
                source,
                destination,
                visibility_mask,
                params,
            ),
            LightPassGeometry::Spot { .. } => self.spot.render(
                device,
                queue,
                encoder,
                quad,
                source,
                destination,
                visibility_mask,
                params,
            ),
            LightPassGeometry::Directional { .. } => self.directional.render(
                device, queue, encoder, quad, source, destination, visibility_mask, params,
            ),
            LightPassGeometry::Area { .. } => self.area.render(
                device,
                queue,
                encoder,
                quad,
                source,
                destination,
                visibility_mask,
                params,
            ),
        }
    }

    pub(crate) fn emission(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        quad: &FullscreenQuadRenderer,
        source_mask: &BishopRenderTarget,
        illumination: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        params: EmissionPassParams,
    ) {
        let uniforms = EmissionUniforms {
            color: [params.color[0], params.color[1], params.color[2], 1.0],
            settings: [
                params.intensity.max(0.0),
                params.halo_spread.max(0.0),
                params.pixel_size.max(1.0),
                if params.pixelated { 1.0 } else { 0.0 },
            ],
            resolution: [destination.width() as f32, destination.height() as f32, 0.0, 0.0],
            pixel_grid_origin: [
                params.pixel_grid_origin[0],
                params.pixel_grid_origin[1],
                0.0,
                0.0,
            ],
        };
        queue.write_buffer(&self.emission.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        self.emission.draw(
            device,
            queue,
            encoder,
            quad,
            source_mask,
            illumination,
            destination,
        );
    }

    pub(crate) fn composite(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        quad: &FullscreenQuadRenderer,
        albedo: &BishopRenderTarget,
        illumination: &BishopRenderTarget,
        destination: &BishopRenderTarget,
    ) {
        self.composite.draw(
            device,
            queue,
            encoder,
            quad,
            albedo,
            illumination,
            destination,
        );
    }

}
