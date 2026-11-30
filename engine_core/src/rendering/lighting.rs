use crate::ecs::{
    AreaLight, DirectionalLight, Entity, Glow, LightSettings, LightingLayerScope, PointLight,
    ShadowSettings, SpotLight, SpriteId,
};
use crate::worlds::RoomLayer;
use bishop::material::EmissionPassParams;
use bishop::prelude::{Rect, Vec2, Vec3};

#[derive(Clone, Copy, Debug)]
pub(crate) enum CollectedLightSource<'a> {
    Point {
        light: &'a PointLight,
        center: Vec2,
    },
    Spot {
        light: &'a SpotLight,
        origin: Vec2,
        direction: Vec2,
    },
    Directional {
        light: &'a DirectionalLight,
        origin: Vec2,
        direction: Vec2,
    },
    Area {
        light: &'a AreaLight,
        center: Vec2,
    },
}

impl CollectedLightSource<'_> {
    fn sort_order(self) -> u8 {
        match self {
            Self::Point { .. } => 0,
            Self::Spot { .. } => 1,
            Self::Directional { .. } => 2,
            Self::Area { .. } => 3,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CollectedLight<'a> {
    pub(crate) entity: Entity,
    pub(crate) source: CollectedLightSource<'a>,
}

impl<'a> CollectedLight<'a> {
    pub(crate) fn settings(self) -> &'a LightSettings {
        match self.source {
            CollectedLightSource::Point { light, .. } => &light.settings,
            CollectedLightSource::Spot { light, .. } => &light.settings,
            CollectedLightSource::Directional { light, .. } => &light.settings,
            CollectedLightSource::Area { light, .. } => &light.settings,
        }
    }

    pub(crate) fn shadow(self) -> ShadowSettings {
        match self.source {
            CollectedLightSource::Point { light, .. } => light.shadow,
            CollectedLightSource::Spot { light, .. } => light.shadow,
            CollectedLightSource::Directional { light, .. } => light.shadow,
            CollectedLightSource::Area { light, .. } => light.shadow,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GlowVisual {
    pub(crate) sprite_id: SpriteId,
    pub(crate) source_rect: Rect,
    pub(crate) destination: Rect,
    pub(crate) flip_x: bool,
}

impl Default for GlowVisual {
    fn default() -> Self {
        Self {
            sprite_id: SpriteId::default(),
            source_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            destination: Rect::new(0.0, 0.0, 0.0, 0.0),
            flip_x: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GlowPassParams {
    pub(crate) color: [f32; 3],
    pub(crate) intensity: f32,
    /// Halo spread in target pixels.
    pub(crate) halo_spread: f32,
    pub(crate) pixelated: bool,
    /// Pixel-grid spacing in target pixels.
    pub(crate) pixel_size: f32,
    pub(crate) pixel_grid_origin: [f32; 2],
}

impl Default for GlowPassParams {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0],
            intensity: 1.0,
            halo_spread: 0.0,
            pixelated: false,
            pixel_size: 1.0,
            pixel_grid_origin: [0.0, 0.0],
        }
    }
}

impl From<GlowPassParams> for EmissionPassParams {
    fn from(params: GlowPassParams) -> Self {
        Self {
            color: params.color,
            intensity: params.intensity,
            halo_spread: params.halo_spread,
            pixelated: params.pixelated,
            pixel_size: params.pixel_size,
            pixel_grid_origin: params.pixel_grid_origin,
        }
    }
}

pub(crate) struct CollectedGlow<'a> {
    pub(crate) entity: Entity,
    pub(crate) glow: &'a Glow,
    pub(crate) source: GlowVisual,
}

/// Prepares room ambient color as a linear RGB multiplier for the ambient pass.
pub(crate) fn ambient_multiplier(darkness: f32, color: Vec3, exposure: f32) -> Vec3 {
    let color = Vec3::new(
        finite_or(color.x, 1.0).max(0.0),
        finite_or(color.y, 1.0).max(0.0),
        finite_or(color.z, 1.0).max(0.0),
    );
    let exposure = finite_or(exposure, 1.0).max(0.0);
    let darkness = finite_or(darkness, 0.0).clamp(0.0, 1.0);
    color * exposure * (1.0 - darkness)
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

/// Returns render-target grid spacing for a world-space pixel size.
pub(crate) fn light_pixel_size_in_target(pixel_size: i32, world_to_target_scale: f32) -> f32 {
    pixel_size.max(1) as f32 * finite_or(world_to_target_scale, 1.0).max(0.0)
}

/// Returns normalized radial falloff for a point light.
#[cfg(test)]
pub(crate) fn point_light_attenuation(distance: f32, radius: f32, exponent: f32) -> f32 {
    if !distance.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return 0.0;
    }

    let exponent = finite_or(exponent, 1.0).max(0.0);
    (1.0 - distance.max(0.0) / radius)
        .clamp(0.0, 1.0)
        .powf(exponent)
}

/// Authored lights and Glow collected for one room layer and depth group.
#[derive(Default)]
pub(crate) struct RoomLayerLighting<'a> {
    /// Authored light sources attached to entities in this layer and depth group.
    pub(crate) lights: Vec<CollectedLight<'a>>,
    /// Glow emitters attached to entities in this layer and depth group.
    pub(crate) glows: Vec<CollectedGlow<'a>>,
}

impl<'a> RoomLayerLighting<'a> {
    /// Adds an entity-relative point light using the entity's interpolated position.
    pub(crate) fn collect_point_light(
        &mut self,
        entity: Entity,
        light: &'a PointLight,
        interpolated_position: Vec2,
    ) {
        self.lights.push(CollectedLight {
            entity,
            source: CollectedLightSource::Point {
                light,
                center: interpolated_position + light.offset,
            },
        });
    }

    /// Adds an entity-relative spotlight using its authored world-space direction.
    pub(crate) fn collect_spot_light(
        &mut self,
        entity: Entity,
        light: &'a SpotLight,
        interpolated_position: Vec2,
    ) {
        self.lights.push(CollectedLight {
            entity,
            source: CollectedLightSource::Spot {
                light,
                origin: interpolated_position + light.offset,
                direction: light.normalized_direction().unwrap_or(light.direction),
            },
        });
    }

    /// Adds a directional light using its authored world-space direction.
    pub(crate) fn collect_directional_light(
        &mut self,
        entity: Entity,
        light: &'a DirectionalLight,
        origin: Vec2,
    ) {
        self.lights.push(CollectedLight {
            entity,
            source: CollectedLightSource::Directional {
                light,
                origin,
                direction: light.normalized_direction().unwrap_or(light.direction),
            },
        });
    }

    /// Adds an entity-relative area light using the entity's interpolated position.
    pub(crate) fn collect_area_light(
        &mut self,
        entity: Entity,
        light: &'a AreaLight,
        interpolated_position: Vec2,
    ) {
        self.lights.push(CollectedLight {
            entity,
            source: CollectedLightSource::Area {
                light,
                center: interpolated_position + light.offset,
            },
        });
    }

    /// Adds an entity-relative Glow with its resolved visual source.
    pub(crate) fn collect_glow(&mut self, entity: Entity, glow: &'a Glow, source: GlowVisual) {
        self.glows.push(CollectedGlow {
            entity,
            glow,
            source,
        });
    }

    /// Sorts collected lights by entity ID and source kind.
    pub(crate) fn sort(&mut self) {
        self.lights
            .sort_by_key(|light| (light.entity, light.source.sort_order()));
        self.glows.sort_by_key(|glow| glow.entity);
    }
}

#[cfg(test)]
pub(crate) fn point_light_affects_layer(
    light: &PointLight,
    owner_layer: RoomLayer,
    target_layer: RoomLayer,
    visible_layers: &[RoomLayer],
) -> bool {
    light_scope_affects_layer(
        light.settings.layer_scope,
        owner_layer,
        target_layer,
        visible_layers,
    )
}

pub(crate) fn light_scope_affects_layer(
    scope: LightingLayerScope,
    owner_layer: RoomLayer,
    target_layer: RoomLayer,
    visible_layers: &[RoomLayer],
) -> bool {
    if !visible_layers.contains(&target_layer) {
        return false;
    }

    match scope {
        LightingLayerScope::OwningLayer => target_layer == owner_layer,
        LightingLayerScope::AllVisibleLayers => true,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ambient_multiplier, point_light_affects_layer, point_light_attenuation,
        light_pixel_size_in_target,
    };
    use crate::ecs::{PointLight, LightingLayerScope};
    use crate::worlds::RoomLayer;
    use bishop::prelude::vec3;

    #[test]
    fn default_ambient_settings_produce_neutral_output() {
        let multiplier = ambient_multiplier(0.0, vec3(1.0, 1.0, 1.0), 1.0);

        assert_eq!(multiplier, vec3(1.0, 1.0, 1.0));
    }

    #[test]
    fn maximum_darkness_produces_zero_ambient_output() {
        let multiplier = ambient_multiplier(1.0, vec3(0.6, 0.8, 0.4), 2.0);

        assert_eq!(multiplier, vec3(0.0, 0.0, 0.0));
    }

    #[test]
    fn non_finite_ambient_values_fall_back_to_neutral_inputs() {
        let multiplier = ambient_multiplier(
            f32::NAN,
            vec3(f32::INFINITY, 0.5, f32::NAN),
            f32::INFINITY,
        );

        assert_eq!(multiplier, vec3(1.0, 0.5, 1.0));
    }

    #[test]
    fn point_light_scope_only_selects_visible_layers() {
        let visible = [RoomLayer::Front, RoomLayer::Back];
        let light = PointLight::default();

        assert!(point_light_affects_layer(
            &light,
            RoomLayer::Back,
            RoomLayer::Back,
            &visible,
        ));
        assert!(!point_light_affects_layer(
            &light,
            RoomLayer::Back,
            RoomLayer::Front,
            &visible,
        ));

        let cross_layer_light = PointLight {
            settings: crate::ecs::LightSettings {
                layer_scope: LightingLayerScope::AllVisibleLayers,
                ..light.settings
            },
            ..light
        };
        assert!(point_light_affects_layer(
            &cross_layer_light,
            RoomLayer::Back,
            RoomLayer::Front,
            &visible,
        ));
        assert!(!point_light_affects_layer(
            &cross_layer_light,
            RoomLayer::Back,
            RoomLayer::Front,
            &[RoomLayer::Back],
        ));
    }

    #[test]
    fn pixel_light_grid_scales_with_world_to_target_zoom() {
        assert_eq!(light_pixel_size_in_target(4, 0.5), 2.0);
        assert_eq!(light_pixel_size_in_target(4, 1.0), 4.0);
        assert_eq!(light_pixel_size_in_target(4, 2.0), 8.0);
        assert_eq!(light_pixel_size_in_target(4, 0.0), 0.0);
    }

    #[test]
    fn point_light_attenuation_falls_to_zero_at_its_radius() {
        assert!(point_light_attenuation(31.0, 32.0, 2.0) > 0.0);
        assert!(point_light_attenuation(31.999, 32.0, 2.0) < 0.001);
        assert_eq!(point_light_attenuation(32.0, 32.0, 2.0), 0.0);
        assert_eq!(point_light_attenuation(33.0, 32.0, 2.0), 0.0);
    }
}
