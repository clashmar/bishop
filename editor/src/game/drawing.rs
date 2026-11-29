use std::collections::HashMap;

use bishop::prelude::*;
use engine_core::{game::Game, worlds::{WorldId, WorldVisual, extract_topology}};
use widgets::{center_text_field, draw_input_field_text, with_theme};

use crate::game::worlds_submode::world_rect;
use crate::{app::SubEditor, editor_assets::assets::circle_120px, game::game_editor::GameEditor, world::coord};

const WORLD_ARROW_HEAD_LENGTH: f32 = 12.0;
const WORLD_ARROW_HEAD_HALF_WIDTH: f32 = 5.0;

impl GameEditor {
    pub(crate) fn draw_worlds(&mut self, ctx: &mut WgpuContext, camera: &Camera2D, game: &mut Game) {
        let world_data: Vec<(WorldId, Vec2, WorldVisual, String)> = game
            .worlds()
            .iter()
            .map(|w| (w.id, w.meta.position, w.meta.visual, w.name.clone()))
            .collect();

        if self.show_world_arrows {
            Self::draw_world_arrows(ctx, game, &world_data);
        }

        for (world_id, position, visual, name) in world_data {
            let texture = match visual {
                WorldVisual::Image(id) => game.sprite_manager.get_texture_from_id(ctx, id),
                WorldVisual::Color(_) => circle_120px(),
            };

            let world_mouse = coord::mouse_world_pos(ctx, camera);
            let bounds = world_rect(position, vec2(texture.width(), texture.height()));
            let is_marquee_highlighted = self.worlds_submode.marquee_intersects(bounds);
            let is_hovered = self.worlds_submode.should_show_hover_highlight(
                bounds.contains(world_mouse),
                self.should_block_canvas(ctx),
            );

            ctx.draw_texture(
                texture,
                position.x,
                position.y,
                world_visual_fill_tint(visual),
            );

            let outline = if self.world_selection.primary() == Some(world_id) {
                Some(with_theme(|theme| (theme.primary, 3.0)))
            } else if self.world_selection.contains(world_id) {
                Some(with_theme(|theme| (theme.highlight, 2.0)))
            } else if is_marquee_highlighted {
                Some(with_theme(|theme| (theme.primary, 1.5)))
            } else if is_hovered {
                Some(with_theme(|theme| (theme.primary, 1.5)))
            } else {
                None
            };
            if let Some((color, thickness)) = outline {
                match visual {
                    WorldVisual::Image(_) => ctx.draw_rectangle_lines(
                        position.x - 2.0,
                        position.y - 2.0,
                        texture.width() + 4.0,
                        texture.height() + 4.0,
                        thickness,
                        color,
                    ),
                    WorldVisual::Color(_) => ctx.draw_circle_lines(
                        position.x + texture.width() / 2.0,
                        position.y + texture.height() / 2.0,
                        texture.width().min(texture.height()) / 2.0 + 2.0,
                        thickness,
                        color,
                    ),
                }
            }

            const NAME_HEIGHT: f32 = 24.0;
            let center = position.x + texture.width() / 2.0;
            let (x, width) = center_text_field(ctx, center, &name);
            let name_rect = Rect::new(
                x,
                position.y + (texture.height() - NAME_HEIGHT) / 2.0,
                width,
                NAME_HEIGHT,
            );
            ctx.draw_rectangle(
                name_rect.x,
                name_rect.y,
                name_rect.w,
                name_rect.h,
                Color::new(0.0, 0.0, 0.0, 0.7),
            );
            draw_input_field_text(ctx, &name, name_rect);
        }
    }

    pub(crate) fn draw_world_arrows(
        ctx: &mut WgpuContext,
        game: &mut Game,
        world_data: &[(WorldId, Vec2, WorldVisual, String)],
    ) {
        let topology = extract_topology(game);
        let bounds: HashMap<WorldId, Rect> = world_data
            .iter()
            .map(|(world_id, position, visual, _name)| {
                let texture = match visual {
                    WorldVisual::Image(id) => game.sprite_manager.get_texture_from_id(ctx, *id),
                    WorldVisual::Color(_) => circle_120px(),
                };
                (
                    *world_id,
                    world_rect(*position, vec2(texture.width(), texture.height())),
                )
            })
            .collect();

        for (&from_world, from_bounds) in &bounds {
            let from_center = from_bounds.center();
            for edge in topology.world_graph.edges_from(from_world) {
                let Some(to_bounds) = bounds.get(&edge.to) else {
                    continue;
                };
                let to_center = to_bounds.center();
                let delta = to_center - from_center;
                if delta.length_squared() == 0.0 {
                    continue;
                }
                let direction = delta.normalize();
                let from = rect_edge_point(*from_bounds, from_center, direction);
                let to = rect_edge_point(*to_bounds, to_center, -direction);
                draw_arrow(
                    ctx,
                    from,
                    to,
                    with_theme(|theme| theme.accent),
                    WORLD_ARROW_HEAD_LENGTH,
                    WORLD_ARROW_HEAD_HALF_WIDTH,
                );
            }
        }
    }
}

fn world_visual_fill_tint(visual: WorldVisual) -> Color {
    match visual {
        WorldVisual::Image(_) => Color::WHITE,
        WorldVisual::Color(color) => color,
    }
}

pub(crate) fn rect_edge_point(bounds: Rect, center: Vec2, direction: Vec2) -> Vec2 {
    let half = vec2(bounds.w * 0.5, bounds.h * 0.5);
    let scale_x = if direction.x.abs() > f32::EPSILON {
        half.x / direction.x.abs()
    } else {
        f32::INFINITY
    };
    let scale_y = if direction.y.abs() > f32::EPSILON {
        half.y / direction.y.abs()
    } else {
        f32::INFINITY
    };
    let scale = scale_x.min(scale_y);
    center + direction * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_edge_point_returns_target_edge_for_horizontal_direction() {
        let bounds = Rect::new(10.0, 20.0, 80.0, 40.0);
        let center = bounds.center();

        assert_eq!(rect_edge_point(bounds, center, vec2(1.0, 0.0)), vec2(90.0, 40.0));
        assert_eq!(rect_edge_point(bounds, center, vec2(-1.0, 0.0)), vec2(10.0, 40.0));
    }
}