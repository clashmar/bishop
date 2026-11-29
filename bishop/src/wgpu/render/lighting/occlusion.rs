use bytemuck::{Pod, Zeroable};
use super::{FULLSCREEN_QUAD_CAMERA_SIZE, PassPipeline};
use crate::material::PointLightPassParams;
use crate::wgpu::render::fullscreen_quad::FullscreenQuadRenderer;
use crate::wgpu::render::render_target::BishopRenderTarget;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OcclusionUniforms {
    center_radius: [f32; 4],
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
            "point_light_visibility_mask_pass",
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
        destination: &BishopRenderTarget,
        params: PointLightPassParams,
    ) {
        let uniforms = OcclusionUniforms {
            center_radius: [
                params.center[0],
                params.center[1],
                params.radius.max(0.0),
                0.0,
            ],
            resolution: [destination.width() as f32, destination.height() as f32, 0.0, 0.0],
        };
        queue.write_buffer(&self.pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        let texture_group = self
            .pipeline
            .create_texture_bind_group(device, occluders, occluders);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("point_light_visibility_mask_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: destination.render_view(),
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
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
