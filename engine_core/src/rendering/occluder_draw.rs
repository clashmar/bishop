use bishop::prelude::{BishopContext, Camera2D, Color, LightPassGeometry, Rect, Vec2};
use crate::ecs::Shape2D;
use crate::assets::SpriteManager;
use crate::rendering::helpers::world_rect_to_screen;
use crate::rendering::occlusion::OccluderRenderSource;
use crate::rendering::renderable::draw_occluder_mask;
use crate::rendering::room_layer_rendering::RoutedOccluder;

pub(super) fn draw_occluder<C: BishopContext>(
    ctx: &mut C,
    sprite_manager: &mut SpriteManager,
    render_cam: &Camera2D,
    target_width: f32,
    target_height: f32,
    occluder: &RoutedOccluder,
    geometry: LightPassGeometry,
) -> Result<Option<Rect>, String> {
    ctx.set_camera(render_cam);
    let world_bounds = occluder
        .source
        .world_bounds()
        .ok_or_else(|| "occluder has invalid render bounds".to_owned())?;
    let Some(screen_bounds) = world_rect_to_screen(
        render_cam,
        world_bounds,
        target_width,
        target_height,
    ) else {
        return Ok(None);
    };
    let light_bounds = match geometry {
        LightPassGeometry::Point { center, radius, .. } => Rect::new(
            center[0] - radius,
            center[1] - radius,
            radius * 2.0,
            radius * 2.0,
        ),
        LightPassGeometry::Spot { origin, range, .. } => Rect::new(
            origin[0] - range,
            origin[1] - range,
            range * 2.0,
            range * 2.0,
        ),
        LightPassGeometry::Directional { .. } => Rect::new(0.0, 0.0, target_width, target_height),
        LightPassGeometry::Area {
            center,
            width,
            height,
            range,
            ..
        } => {
            let radius = range + (width * width + height * height).sqrt() * 0.5;
            Rect::new(
                center[0] - radius,
                center[1] - radius,
                radius * 2.0,
                radius * 2.0,
            )
        }
    };
    if !screen_bounds.overlaps(&light_bounds) {
        return Ok(None);
    }

    match &occluder.source {
        OccluderRenderSource::Alpha {
            sprite_id,
            source_rect,
            destination,
            flip_x,
        } => {
            if !draw_occluder_mask(
                ctx,
                sprite_manager,
                *sprite_id,
                *source_rect,
                *destination,
                *flip_x,
            ) {
                return Err(format!(
                    "alpha visual for occluder {:?} could not be drawn",
                    occluder.entity,
                ));
            }
        }
        OccluderRenderSource::Geometry { shape, top_left } => {
            draw_solid_geometry(ctx, *shape, *top_left);
        }
        OccluderRenderSource::TileCell { bounds } => {
            ctx.draw_rectangle(bounds.x, bounds.y, bounds.w, bounds.h, Color::WHITE);
        }
    }
    Ok(Some(Rect::new(
        screen_bounds.x - 1.0,
        screen_bounds.y - 1.0,
        screen_bounds.w + 2.0,
        screen_bounds.h + 2.0,
    )))
}

fn draw_solid_geometry<C: BishopContext>(ctx: &mut C, shape: Shape2D, top_left: Vec2) {
    match shape {
        Shape2D::Aabb { width, height } => {
            ctx.draw_rectangle(top_left.x, top_left.y, width, height, Color::WHITE);
        }
        Shape2D::Circle { radius } => {
            ctx.draw_circle(top_left.x + radius, top_left.y + radius, radius, Color::WHITE);
        }
        Shape2D::Capsule { radius, height } => {
            ctx.draw_rectangle(
                top_left.x,
                top_left.y + radius,
                radius * 2.0,
                height,
                Color::WHITE,
            );
            ctx.draw_circle(top_left.x + radius, top_left.y + radius, radius, Color::WHITE);
            ctx.draw_circle(
                top_left.x + radius,
                top_left.y + radius + height,
                radius,
                Color::WHITE,
            );
        }
        Shape2D::Point => {}
    }
}
