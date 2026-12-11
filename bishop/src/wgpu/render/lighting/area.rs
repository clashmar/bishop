use super::super::fullscreen_quad::FullscreenQuadRenderer;
use super::super::render_target::BishopRenderTarget;
use super::{PassPipeline, SOFT_SHADOW_VISIBILITY};
use crate::material::{
    LightPassGeometry, LightPassParams, SHADOW_STRENGTH_MAX, SHADOW_STRENGTH_MIN,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AreaLightUniforms {
    color_intensity: [f32; 4],
    settings: [f32; 4],
    geometry_center_size: [f32; 4],
    geometry_rotation_range: [f32; 4],
    resolution: [f32; 4],
    pixel_grid_origin: [f32; 4],
    shadow: [f32; 4],
}

pub(super) struct AreaLightPass {
    pipeline: PassPipeline,
}

impl AreaLightPass {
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
            std::mem::size_of::<AreaLightUniforms>() as u64,
            "area_light_pass",
            format!(
                "{vertex}\n{SOFT_SHADOW_VISIBILITY}\n{}",
                include_str!("../shaders/area_light.wgsl"),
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
        let LightPassGeometry::Area {
            center,
            width,
            height,
            rotation_radians,
            range,
            attenuation,
        } = params.geometry
        else {
            unreachable!("area pass requires area geometry")
        };
        let uniforms = AreaLightUniforms {
            color_intensity: [params.color[0], params.color[1], params.color[2], params.intensity.max(0.0)],
            settings: [
                attenuation.max(0.0),
                params.pixel_size.max(1.0),
                if params.pixelated { 1.0 } else { 0.0 },
                if visibility_mask.is_some() { 1.0 } else { 0.0 },
            ],
            geometry_center_size: [center[0], center[1], width.max(0.0), height.max(0.0)],
            geometry_rotation_range: [rotation_radians, range.max(0.0), 0.0, 0.0],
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
