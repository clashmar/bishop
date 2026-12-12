use super::super::fullscreen_quad::FullscreenQuadRenderer;
use super::super::render_target::BishopRenderTarget;
use super::{PassPipeline, SOFT_SHADOW_VISIBILITY};
use crate::material::{
    LightPassGeometry, LightPassParams, SHADOW_STRENGTH_MAX, SHADOW_STRENGTH_MIN,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SpotLightUniforms {
    color_intensity: [f32; 4],
    settings: [f32; 4],
    geometry_origin_range: [f32; 4],
    geometry_direction_angles: [f32; 4],
    resolution: [f32; 4],
    pixel_grid_origin: [f32; 4],
    shadow: [f32; 4],
}

pub(super) struct SpotLightPass {
    pipeline: PassPipeline,
}

impl SpotLightPass {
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
            std::mem::size_of::<SpotLightUniforms>() as u64,
            "spot_light_pass",
            format!(
                "{vertex}\n{SOFT_SHADOW_VISIBILITY}\n{}",
                include_str!("../shaders/spot_light.wgsl"),
            ),
        );
        Self { pipeline }
    }

    pub(super) fn render(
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
        let LightPassGeometry::Spot {
            origin,
            direction,
            range,
            attenuation,
            inner_angle_radians,
            outer_angle_radians,
        } = params.geometry
        else {
            unreachable!("spot pass requires spot geometry")
        };
        let uniforms = SpotLightUniforms {
            color_intensity: [params.color[0], params.color[1], params.color[2], params.intensity.max(0.0)],
            settings: [
                attenuation.max(0.0),
                params.pixel_size.max(1.0),
                if params.pixelated { 1.0 } else { 0.0 },
                if visibility_mask.is_some() { 1.0 } else { 0.0 },
            ],
            geometry_origin_range: [origin[0], origin[1], range.max(0.0), 0.0],
            geometry_direction_angles: [
                direction[0],
                direction[1],
                inner_angle_radians,
                outer_angle_radians,
            ],
            resolution: [destination.width() as f32, destination.height() as f32, 0.0, 0.0],
            pixel_grid_origin: [params.pixel_grid_origin[0], params.pixel_grid_origin[1], 0.0, 0.0],
            shadow: [
                params.shadow_softness.max(0.0),
                params.shadow_strength.clamp(SHADOW_STRENGTH_MIN, SHADOW_STRENGTH_MAX),
                0.0,
                0.0,
            ],
        };
        queue.write_buffer(&self.pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        self.pipeline.draw(
            device,
            queue,
            encoder,
            quad,
            source,
            visibility_mask.unwrap_or(source),
            destination,
        );
    }
}
