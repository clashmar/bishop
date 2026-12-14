use bytemuck::{Pod, Zeroable};
use super::{FULLSCREEN_QUAD_CAMERA_SIZE, PassPipeline};
use crate::material::{LightPassGeometry, LightVisibilityParams};
use crate::wgpu::render::fullscreen_quad::FullscreenQuadRenderer;
use crate::wgpu::render::render_target::BishopRenderTarget;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OcclusionUniforms {
    source: [f32; 4],
    shape: [f32; 4],
    direction_angles: [f32; 4],
    occluder_bounds: [f32; 4],
    pixel_grid_padding: [f32; 4],
    shadow_fade: [f32; 4],
    resolution: [f32; 4],
}

pub(super) struct OcclusionMaskRenderer {
    pipeline: PassPipeline,
}

impl OcclusionMaskRenderer {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        camera_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let vertex = include_str!("../shaders/vertex.wgsl");
        let pipeline = PassPipeline::new(
            device,
            format,
            camera_layout,
            std::mem::size_of::<OcclusionUniforms>() as u64,
            "light_visibility_mask_pass",
            format!("{vertex}\n{}", include_str!("../shaders/occlusion.wgsl")),
        );
        Self { pipeline }
    }

    pub(super) fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        quad: &FullscreenQuadRenderer,
        occluders: &BishopRenderTarget,
        previous_visibility: &BishopRenderTarget,
        destination: &BishopRenderTarget,
        params: LightVisibilityParams,
    ) {
        let LightVisibilityParams {
            geometry,
            occluder_bounds,
            pixel_grid_cull_padding,
            shadow_fade_strength,
            occlusion,
            self_shadow_receiver,
        } = params;
        let mut uniforms = OcclusionUniforms {
            source: [0.0; 4],
            shape: [0.0; 4],
            direction_angles: [0.0; 4],
            occluder_bounds: occluder_bounds
                .map(|bounds| [bounds.left(), bounds.top(), bounds.right(), bounds.bottom()])
                .unwrap_or([0.0; 4]),
            pixel_grid_padding: [pixel_grid_cull_padding.max(0.0), 0.0, 0.0, 0.0],
            shadow_fade: [
                shadow_fade_strength.clamp(0.0, 1.0),
                occlusion.clamp(0.0, 1.0),
                if self_shadow_receiver { 1.0 } else { 0.0 },
                0.0,
            ],
            resolution: [destination.width() as f32, destination.height() as f32, 0.0, 0.0],
        };
        match geometry {
            LightPassGeometry::Point { center, radius, .. } => {
                uniforms.source = [center[0], center[1], radius.max(0.0), 0.0];
            }
            LightPassGeometry::Spot {
                origin,
                direction,
                range,
                inner_angle_radians,
                outer_angle_radians,
                ..
            } => {
                uniforms.source = [origin[0], origin[1], range.max(0.0), 0.0];
                uniforms.shape[3] = 1.0;
                uniforms.direction_angles = [
                    direction[0],
                    direction[1],
                    inner_angle_radians,
                    outer_angle_radians,
                ];
            }
            LightPassGeometry::Directional { direction } => {
                uniforms.shape[3] = 2.0;
                uniforms.direction_angles = [direction[0], direction[1], 0.0, 0.0];
            }
            LightPassGeometry::Area {
                center,
                width,
                height,
                rotation_radians,
                range,
                ..
            } => {
                uniforms.source = [center[0], center[1], range.max(0.0), 0.0];
                uniforms.shape = [width.max(0.0), height.max(0.0), rotation_radians, 3.0];
            }
        }
        queue.write_buffer(&self.pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        let texture_group = self
            .pipeline
            .create_texture_bind_group(device, previous_visibility, occluders);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("point_light_visibility_mask_pass"),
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
        pass.set_pipeline(&self.pipeline.pipeline);
        quad.prepare_pass(&mut pass);
        pass.set_bind_group(1, &self.pipeline.uniform_bind_group, &[]);
        pass.set_bind_group(2, &texture_group, &[]);
        quad.draw(&mut pass);
    }
}
