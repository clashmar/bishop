use crate::animation::controller::{
    AnimationControllerManager, ControllerPlayback, evaluate_controller,
};
use crate::animation::{ClipId, resolve_sprite_id};
use crate::assets::AssetRegistry;
use crate::assets::sprite_manager::SpriteManager;
use crate::ecs::{Animation, CurrentFrame, PlayerProxy, SpriteId};
use crate::ecs::ecs::Ecs;
use crate::ecs::entity::Entity;
use crate::game::{Game, GameCtxMut};
use crate::rendering::helpers::pivot_adjusted_position;
use crate::rendering::renderable::{EntityDrawParams, Renderable};
use crate::worlds::room::RoomId;
use bishop::prelude::*;
use std::collections::HashSet;

/// Owns animation frame advancement and state-machine evaluation across update phases.
#[derive(Debug, Default)]
pub struct AnimationSystem {
    controller_manager: AnimationControllerManager,
}

impl AnimationSystem {
    /// Advances active-room clips before scripts observe the current frame.
    pub fn advance_before_scripts(
        &mut self,
        loader: &impl TextureLoader,
        game_ctx: &mut GameCtxMut<'_>,
        dt: f32,
    ) {
        let Some(room_id) = game_ctx
            .world
            .as_deref()
            .and_then(|world| world.current_room().map(|room| room.id))
        else {
            return;
        };
        let entities = animation_entities_for_room(game_ctx.ecs, room_id);
        update_entity_animations(
            loader,
            game_ctx.ecs,
            game_ctx.asset_registry,
            game_ctx.sprite_manager,
            dt,
            &entities,
        );
    }

    /// Evaluates state-machine transitions after scripts have updated the game.
    pub fn evaluate_after_scripts(&mut self, game: &mut Game) {
        let source = game.runtime_source.clone();
        let game_ctx = game.ctx_mut();
        let Some(room_id) = game_ctx
            .world
            .as_deref()
            .and_then(|world| world.current_room().map(|room| room.id))
        else {
            return;
        };
        let entities = animation_entities_for_room(game_ctx.ecs, room_id);
        for entity in entities {
            let Some(controller_id) = game_ctx
                .ecs
                .get::<Animation>(entity)
                .and_then(|animation| animation.controller)
            else {
                continue;
            };

            match self.controller_manager.get_or_load(
                controller_id,
                game_ctx.asset_registry,
                source.as_ref(),
            ) {
                Ok(controller) => {
                    if let Some(mut animation) =
                        game_ctx.ecs.get_store_mut::<Animation>().take(entity)
                    {
                        evaluate_controller(&mut animation, controller, game_ctx.ecs, entity);
                        game_ctx
                            .ecs
                            .get_store_mut::<Animation>()
                            .insert(entity, animation);
                    }
                }
                Err(diagnostic) => {
                    if let Some(animation) = game_ctx.ecs.get_mut::<Animation>(entity) {
                        animation.controller_diagnostic = Some(diagnostic.clone());
                    }
                }
            }
        }
    }
}

/// Returns room entities and the real player when the room contains a player proxy.
pub fn animation_entities_for_room(ecs: &Ecs, room_id: RoomId) -> HashSet<Entity> {
    let mut entities = ecs.entities_in_room(room_id).clone();
    let has_spawn_point = entities.iter().any(|entity| ecs.has::<PlayerProxy>(*entity));
    if has_spawn_point && let Some(player) = ecs.get_player_entity() {
        entities.insert(player);
    }
    entities
}

/// Updates animation state for the supplied entities.
pub fn update_entity_animations(
    loader: &impl TextureLoader,
    ecs: &mut Ecs,
    asset_registry: &mut AssetRegistry,
    sprite_manager: &mut SpriteManager,
    dt: f32,
    entities: &HashSet<Entity>,
) {
    let anim_store = ecs.get_store_mut::<Animation>();

    let mut frames: Vec<(Entity, CurrentFrame)> = vec![];
    let mut to_remove: Vec<Entity> = vec![];

    for (entity, animation) in anim_store.data.iter_mut() {
        if !entities.contains(entity) {
            continue;
        }

        // Bail out early if there is no active clip.
        let Some(current_id) = &animation.current.clone() else {
            to_remove.push(*entity);
            continue;
        };

        // Get the sprite id
        let (sprite_id, resolved) =
            get_sprite_id(loader, animation, current_id, asset_registry, sprite_manager);

        if resolved {
            animation.update_cache_entry(current_id, sprite_id);
        }

        let Some(clip) = animation.clips.get(current_id) else {
            continue;
        };
        let looping = animation
            .controller_runtime
            .filter(|runtime| {
                animation.controller == Some(runtime.controller_id) && !animation.controller_override
            })
            .map(|runtime| runtime.playback == ControllerPlayback::Loop)
            .unwrap_or(clip.looping);

        let clip_state = animation.states.get_mut(current_id).unwrap();

        if looping {
            clip_state.finished = false;
        }

        // Advance the timer with speed multiplier applied (0.0 means default speed of 1.0)
        let speed = if animation.speed_multiplier == 0.0 {
            1.0
        } else {
            animation.speed_multiplier
        };
        clip_state.timer += dt * speed;

        loop {
            let frame_index = clip_state.row * clip.cols + clip_state.col;
            let frame_time = if !clip.frame_durations.is_empty() {
                clip.frame_durations
                    .get(frame_index)
                    .copied()
                    .unwrap_or(1.0 / clip.fps.max(0.001))
            } else {
                1.0 / clip.fps.max(0.001)
            };

            if clip_state.timer < frame_time {
                break;
            }

            clip_state.timer -= frame_time;
            clip_state.col += 1;
            if clip_state.col >= clip.cols {
                clip_state.col = 0;
                clip_state.row += 1;
                if clip_state.row >= clip.rows {
                    if looping {
                        clip_state.row = 0;
                    } else {
                        clip_state.finished = true;
                        clip_state.row = clip.rows - 1;
                        clip_state.col = clip.cols - 1;
                        break;
                    }
                }
            }
        }

        let frame = CurrentFrame {
            clip_id: animation.current.clone().unwrap(),
            col: clip_state.col,
            row: clip_state.row,
            offset: clip.offset,
            sprite_id,
            frame_size: clip.frame_size,
            flip_x: animation.flip_x,
        };

        frames.push((*entity, frame));
    }

    for (entity, frame) in frames {
        ecs.add_component_to_entity(entity, frame)
    }

    // Remove stale CurrentFrame components from entities with no active clip
    let frame_store = ecs.get_store_mut::<CurrentFrame>();
    for entity in to_remove {
        frame_store.remove(entity);
    }
}

impl Renderable for CurrentFrame {
    fn dimensions(&self, _sprite_manager: &SpriteManager) -> Option<Vec2> {
        Some(self.frame_size)
    }

    fn draw<C: BishopContext>(
        &self,
        ctx: &mut C,
        sprite_manager: &mut SpriteManager,
        params: &EntityDrawParams,
    ) -> bool {
        if self.sprite_id.0 == 0 {
            return false;
        }
        let tex = sprite_manager.get_texture_from_id(ctx, self.sprite_id);
        let frame_w = self.frame_size.x;
        let frame_h = self.frame_size.y;
        let src = Rect::new(
            self.col as f32 * frame_w,
            self.row as f32 * frame_h,
            frame_w,
            frame_h,
        );
        let draw_base = pivot_adjusted_position(params.pos, self.frame_size, params.pivot);
        let draw_x = draw_base.x + self.offset.x;
        let draw_y = draw_base.y + self.offset.y;
        ctx.draw_texture_ex(
            tex,
            draw_x,
            draw_y,
            params.color,
            DrawTextureParams {
                dest_size: Some(Vec2::new(frame_w, frame_h)),
                source: Some(src),
                flip_x: self.flip_x,
                ..Default::default()
            },
        );
        true
    }
}

/// Return the SpriteId for for the current animation clip.
fn get_sprite_id(
    loader: &impl TextureLoader,
    animation: &Animation,
    current_id: &ClipId,
    asset_registry: &mut AssetRegistry,
    sprite_manager: &mut SpriteManager,
) -> (SpriteId, bool) {
    if let Some(&cached) = animation.sprite_cache.get(current_id)
        && cached.0 != 0
    {
        return (cached, false);
    }

    let resolved = resolve_sprite_id(
        loader,
        asset_registry,
        sprite_manager,
        &animation.variant,
        current_id,
    );

    (resolved, true)
}
