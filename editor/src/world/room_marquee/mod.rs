use crate::shared::selection::{
    box_selection_drag_started,
    draw_selection_box,
    rect_from_two_points,
    rects_intersect,
};
use crate::world::drawing::scaled_room_rect;
use crate::world::room_selection::RoomSelection;
use bishop::prelude::{Rect, Vec2, WgpuContext};
use bishop::Draw;
use engine_core::theme::with_theme;
use engine_core::worlds::{Room, RoomId};

#[derive(Default)]
pub(super) struct RoomMarquee {
    start_world: Option<Vec2>,
    start_screen: Option<Vec2>,
    current_world: Option<Vec2>,
    current_screen: Option<Vec2>,
    additive: bool,
}

impl RoomMarquee {
    pub(super) fn begin(&mut self, world: Vec2, screen: Vec2, additive: bool) {
        self.start_world = Some(world);
        self.start_screen = Some(screen);
        self.current_world = Some(world);
        self.current_screen = Some(screen);
        self.additive = additive;
    }

    pub(super) fn update(&mut self, world: Vec2, screen: Vec2) {
        if self.is_active() {
            self.current_world = Some(world);
            self.current_screen = Some(screen);
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.start_world.is_some()
    }

    pub(super) fn preview(&self) -> Option<(Vec2, Vec2)> {
        Some((self.start_world?, self.current_world?))
    }

    pub(super) fn is_dragging(&self) -> bool {
        match (self.start_screen, self.current_screen) {
            (Some(start), Some(end)) => box_selection_drag_started(start, end),
            _ => false,
        }
    }

    pub(super) fn intersects(&self, bounds: Rect) -> bool {
        self.is_dragging()
            && self.preview().is_some_and(|(start, end)| {
                rects_intersect(rect_from_two_points(start, end), bounds)
            })
    }

    pub(super) fn draw(
        &self,
        ctx: &mut WgpuContext,
        rooms: &[Room],
        grid_size: f32,
        selection: &RoomSelection,
    ) {
        if !self.is_dragging() {
            return;
        }
        let Some((start, end)) = self.preview() else {
            return;
        };
        let color = with_theme(|theme| theme.primary);
        let inset = grid_size;

        for room in rooms {
            let rect = scaled_room_rect(room, grid_size);
            if selection.contains(room.id) || !self.intersects(rect) {
                continue;
            }
            ctx.draw_rectangle(
                rect.x + inset / 2.0,
                rect.y + inset / 2.0,
                rect.w - inset,
                rect.h - inset,
                color.with_alpha(0.2),
            );
        }

        draw_selection_box(ctx, start, end, grid_size);
    }

    pub(super) fn finish(
        &mut self,
        selection: &mut RoomSelection,
        end_world: Vec2,
        end_screen: Vec2,
        room_bounds: &[(RoomId, Rect)],
    ) -> bool {
        let (Some(start_world), Some(start_screen)) = (self.start_world, self.start_screen) else {
            self.cancel();
            return false;
        };
        let additive = self.additive;
        self.cancel();

        selection.apply_marquee(
            start_world,
            end_world,
            start_screen,
            end_screen,
            room_bounds,
            additive,
        )
    }

    pub(super) fn cancel(&mut self) {
        self.start_world = None;
        self.start_screen = None;
        self.current_world = None;
        self.current_screen = None;
        self.additive = false;
    }
}

#[cfg(test)]
mod tests;
