use crate::shared::selection::{
    box_selection_drag_started, rect_from_two_points, rects_intersect,
};
use bishop::prelude::{Rect, Vec2};
use engine_core::worlds::RoomId;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct RoomSelection {
    selected: HashSet<RoomId>,
    primary: Option<RoomId>,
}

impl RoomSelection {
    pub(super) fn primary(&self) -> Option<RoomId> {
        self.primary
    }

    pub(super) fn contains(&self, room_id: RoomId) -> bool {
        self.selected.contains(&room_id)
    }

    pub(super) fn selected_ids(&self) -> impl Iterator<Item = RoomId> + '_ {
        self.selected.iter().copied()
    }

    pub(super) fn clear(&mut self) {
        self.selected.clear();
        self.primary = None;
    }

    pub(super) fn select_only(&mut self, room_id: RoomId) {
        self.selected.clear();
        self.selected.insert(room_id);
        self.primary = Some(room_id);
    }

    pub(super) fn cycle_primary(
        &mut self,
        room_order: &[RoomId],
        forward: bool,
    ) -> Option<RoomId> {
        if room_order.is_empty() {
            return None;
        }

        let current_index = self
            .primary
            .and_then(|primary| room_order.iter().position(|room_id| *room_id == primary));
        let target_index = match current_index {
            Some(index) if forward => (index + 1) % room_order.len(),
            Some(index) => (index + room_order.len() - 1) % room_order.len(),
            None if forward => 0,
            None => room_order.len() - 1,
        };
        let target = room_order[target_index];
        self.select_only(target);
        Some(target)
    }

    pub(super) fn apply_marquee(
        &mut self,
        start_world: Vec2,
        end_world: Vec2,
        start_screen: Vec2,
        end_screen: Vec2,
        room_bounds: &[(RoomId, Rect)],
        additive: bool,
    ) -> bool {
        if !box_selection_drag_started(start_screen, end_screen) {
            return false;
        }

        let marquee = rect_from_two_points(start_world, end_world);
        let hits: Vec<RoomId> = room_bounds
            .iter()
            .filter(|(_, bounds)| rects_intersect(marquee, *bounds))
            .map(|(room_id, _)| *room_id)
            .collect();
        if !additive {
            self.clear();
        }
        self.add_all_with_minimum_primary(&hits)
    }

    pub(super) fn add_all_with_minimum_primary(&mut self, room_ids: &[RoomId]) -> bool {
        let Some(primary) = room_ids.iter().copied().min() else {
            return false;
        };
        self.selected.extend(room_ids.iter().copied());
        self.primary = Some(primary);
        true
    }

    pub(super) fn toggle(&mut self, room_id: RoomId) {
        if self.selected.remove(&room_id) {
            if self.primary == Some(room_id) {
                self.primary = self.selected.iter().copied().min();
            }
            return;
        }

        self.selected.insert(room_id);
        self.primary = Some(room_id);
    }

    pub(super) fn set_primary(&mut self, room_id: RoomId) {
        if self.selected.contains(&room_id) {
            self.primary = Some(room_id);
        }
    }

    pub(super) fn retain_existing_ids(&mut self, existing_ids: &HashSet<RoomId>) {
        self.selected.retain(|room_id| existing_ids.contains(room_id));
        if self.primary.is_some_and(|room_id| !self.selected.contains(&room_id)) {
            self.primary = self.selected.iter().copied().min();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RoomSelection;
    use bishop::prelude::{Rect, Vec2};
    use engine_core::worlds::RoomId;
    use std::collections::HashSet;

    #[test]
    fn clear_with_selection_removes_all_ids_and_primary() {
        let mut selection = RoomSelection::default();
        let selected = RoomId(1);
        selection.select_only(selected);

        selection.clear();

        assert_eq!(selection.primary(), None);
        assert_eq!(selection.selected_ids().count(), 0);
        assert!(!selection.contains(selected));
    }

    #[test]
    fn select_only_with_existing_selection_replaces_selection_and_sets_primary() {
        let mut selection = RoomSelection::default();
        let first = RoomId(1);
        let second = RoomId(2);

        selection.select_only(first);
        selection.select_only(second);

        assert_eq!(selection.primary(), Some(second));
        assert!(!selection.contains(first));
        assert!(selection.contains(second));
    }

    #[test]
    fn toggle_with_unselected_room_adds_it_and_sets_primary() {
        let mut selection = RoomSelection::default();
        let first = RoomId(1);
        let second = RoomId(2);

        selection.select_only(first);
        selection.toggle(second);

        assert!(selection.contains(first));
        assert!(selection.contains(second));
        assert_eq!(selection.primary(), Some(second));
    }

    #[test]
    fn toggle_selected_primary_removes_it_and_repairs_primary() {
        let mut selection = RoomSelection::default();
        let first = RoomId(1);
        let second = RoomId(2);
        let third = RoomId(3);

        selection.select_only(third);
        selection.toggle(second);
        selection.toggle(first);
        selection.toggle(first);

        assert_eq!(selection.primary(), Some(second));
        assert!(!selection.contains(first));
    }

    #[test]
    fn set_primary_with_unselected_room_keeps_current_primary() {
        let mut selection = RoomSelection::default();
        let selected = RoomId(1);
        let unselected = RoomId(2);

        selection.select_only(selected);
        selection.set_primary(unselected);

        assert_eq!(selection.primary(), Some(selected));
    }

    #[test]
    fn retain_existing_with_stale_ids_prunes_selection_and_primary() {
        let mut selection = RoomSelection::default();
        let existing = RoomId(1);
        let stale = RoomId(2);
        selection.select_only(existing);
        selection.toggle(stale);

        selection.retain_existing_ids(&HashSet::from([existing]));

        assert_eq!(selection.primary(), Some(existing));
        assert!(selection.contains(existing));
        assert!(!selection.contains(stale));
    }

    #[test]
    fn cycle_primary_with_room_order_wraps_and_replaces_selection() {
        let room_order = [RoomId(1), RoomId(2), RoomId(3)];
        let mut selection = RoomSelection::default();
        selection.select_only(room_order[2]);
        selection.toggle(room_order[0]);
        selection.set_primary(room_order[2]);

        assert_eq!(selection.cycle_primary(&room_order, true), Some(room_order[0]));
        assert_eq!(selection.primary(), Some(room_order[0]));
        assert!(selection.contains(room_order[0]));
        assert!(!selection.contains(room_order[2]));
    }

    #[test]
    fn cycle_primary_without_selection_chooses_order_boundary() {
        let room_order = [RoomId(1), RoomId(2), RoomId(3)];
        let mut selection = RoomSelection::default();

        assert_eq!(selection.cycle_primary(&room_order, true), Some(room_order[0]));
        assert_eq!(selection.cycle_primary(&room_order, false), Some(room_order[2]));
    }

    #[test]
    fn cycle_primary_with_empty_room_order_keeps_selection_unchanged() {
        let mut selection = RoomSelection::default();
        let selected = RoomId(1);
        selection.select_only(selected);

        assert_eq!(selection.cycle_primary(&[], true), None);
        assert_eq!(selection.primary(), Some(selected));
        assert!(selection.contains(selected));
    }

    #[test]
    fn apply_marquee_replaces_selection_with_intersecting_rooms() {
        let mut selection = RoomSelection::default();
        let existing = RoomId(9);
        let first_hit = RoomId(3);
        let second_hit = RoomId(2);
        selection.select_only(existing);
        let room_bounds = [
            (first_hit, Rect::new(20.0, 20.0, 40.0, 40.0)),
            (second_hit, Rect::new(45.0, 45.0, 30.0, 30.0)),
            (RoomId(4), Rect::new(100.0, 100.0, 30.0, 30.0)),
        ];

        let applied = selection.apply_marquee(
            Vec2::new(0.0, 0.0),
            Vec2::new(50.0, 50.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 20.0),
            &room_bounds,
            false,
        );

        assert!(applied);
        assert!(!selection.contains(existing));
        assert!(selection.contains(first_hit));
        assert!(selection.contains(second_hit));
        assert_eq!(selection.primary(), Some(second_hit));
    }

    #[test]
    fn apply_marquee_adds_hits_without_toggling_existing_rooms_off() {
        let mut selection = RoomSelection::default();
        let existing_hit = RoomId(1);
        let added_hit = RoomId(2);
        selection.select_only(existing_hit);
        selection.toggle(RoomId(9));
        let room_bounds = [
            (existing_hit, Rect::new(0.0, 0.0, 20.0, 20.0)),
            (added_hit, Rect::new(20.0, 0.0, 20.0, 20.0)),
        ];

        let applied = selection.apply_marquee(
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 20.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 20.0),
            &room_bounds,
            true,
        );

        assert!(applied);
        assert!(selection.contains(existing_hit));
        assert!(selection.contains(added_hit));
        assert_eq!(selection.primary(), Some(existing_hit));
    }

    #[test]
    fn apply_marquee_uses_screen_threshold_and_direction_independent_bounds() {
        let mut selection = RoomSelection::default();
        let hit = RoomId(1);
        let room_bounds = [(hit, Rect::new(10.0, 10.0, 20.0, 20.0))];

        let too_short = selection.apply_marquee(
            Vec2::new(30.0, 30.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(30.0, 30.0),
            Vec2::new(34.0, 30.0),
            &room_bounds,
            false,
        );
        assert!(!too_short);
        assert!(!selection.contains(hit));

        let applied = selection.apply_marquee(
            Vec2::new(30.0, 30.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(30.0, 30.0),
            Vec2::new(40.0, 30.0),
            &room_bounds,
            false,
        );

        assert!(applied);
        assert!(selection.contains(hit));
    }

    #[test]
    fn apply_empty_additive_marquee_preserves_selection() {
        let mut selection = RoomSelection::default();
        let selected = RoomId(1);
        selection.select_only(selected);
        let room_bounds = [(RoomId(2), Rect::new(100.0, 100.0, 20.0, 20.0))];

        let applied = selection.apply_marquee(
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 40.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 10.0),
            &room_bounds,
            true,
        );

        assert!(!applied);
        assert!(selection.contains(selected));
        assert_eq!(selection.primary(), Some(selected));
    }

    #[test]
    fn apply_empty_replacement_marquee_clears_selection() {
        let mut selection = RoomSelection::default();
        let selected = RoomId(1);
        selection.select_only(selected);
        let room_bounds = [(RoomId(2), Rect::new(100.0, 100.0, 20.0, 20.0))];

        let applied = selection.apply_marquee(
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 40.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 10.0),
            &room_bounds,
            false,
        );

        assert!(!applied);
        assert!(!selection.contains(selected));
        assert_eq!(selection.primary(), None);
    }
}
