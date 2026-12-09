use super::graph_fixture;
use crate::animation_controller::geometry::marquee_hits;
use crate::animation_controller::interaction::{GraphSelection, SelectableGraphItem};
use bishop::prelude::Rect;
use engine_core::animation::controller::{AnimationStateId, AnimationTransitionId};

#[test]
fn animation_controller_graph_geometry_click_selects_a_state() {
    let mut selection = GraphSelection::default();

    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), false);

    assert_eq!(selection.states(), &[AnimationStateId(0)]);
    assert!(selection.transitions().is_empty());
}

#[test]
fn animation_controller_graph_geometry_modifier_toggle_adds_and_removes_items() {
    let mut selection = GraphSelection::default();

    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), false);
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(1))), true);
    assert_eq!(selection.states(), &[AnimationStateId(0), AnimationStateId(1)]);

    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), true);
    assert_eq!(selection.states(), &[AnimationStateId(1)]);
}

#[test]
fn animation_controller_graph_geometry_marquee_selects_intersecting_items() {
    let controller = graph_fixture();
    let hits = marquee_hits(&controller, Rect::new(-100.0, -50.0, 220.0, 100.0));
    let mut selection = GraphSelection::default();

    selection.marquee(hits, false);

    assert_eq!(selection.states(), &[AnimationStateId(0)]);
    assert_eq!(selection.transitions(), &[AnimationTransitionId(4)]);
}

#[test]
fn animation_controller_graph_selection_last_added_state_is_primary() {
    let mut selection = GraphSelection::default();
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), false);
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(1))), true);

    assert_eq!(selection.primary_state(), Some(AnimationStateId(1)));
}

#[test]
fn animation_controller_graph_selection_removing_primary_promotes_previous_state() {
    let mut selection = GraphSelection::default();
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), false);
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(1))), true);
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(1))), true);

    assert_eq!(selection.primary_state(), Some(AnimationStateId(0)));
}

#[test]
fn animation_controller_graph_selection_dragging_selected_state_preserves_group() {
    let mut selection = GraphSelection::default();
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), false);
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(1))), true);

    selection.prepare_state_drag(AnimationStateId(0), false);

    assert_eq!(selection.states(), &[AnimationStateId(0), AnimationStateId(1)]);
}

#[test]
fn animation_controller_graph_selection_dragging_unselected_state_replaces_group() {
    let mut selection = GraphSelection::default();
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), false);

    selection.prepare_state_drag(AnimationStateId(1), false);

    assert_eq!(selection.states(), &[AnimationStateId(1)]);
}

#[test]
fn animation_controller_graph_selection_shift_drag_adds_state_to_group() {
    let mut selection = GraphSelection::default();
    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), false);

    selection.prepare_state_drag(AnimationStateId(1), true);

    assert_eq!(selection.states(), &[AnimationStateId(0), AnimationStateId(1)]);
}

#[test]
fn animation_controller_graph_geometry_empty_click_clears_selection() {
    let mut selection = GraphSelection::default();

    selection.click(Some(SelectableGraphItem::State(AnimationStateId(0))), false);
    selection.click(Some(SelectableGraphItem::Transition(AnimationTransitionId(4))), true);
    selection.click(None, false);

    assert!(selection.states().is_empty());
    assert!(selection.transitions().is_empty());
}
