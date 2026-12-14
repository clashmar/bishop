use engine_core::animation::controller::{AnimationStateId, AnimationTransitionId};

use super::geometry::GraphHit;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SelectableGraphItem {
    State(AnimationStateId),
    Transition(AnimationTransitionId),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct GraphSelection {
    pub(super) states: Vec<AnimationStateId>,
    pub(super) transitions: Vec<AnimationTransitionId>,
}

impl GraphSelection {
    pub(crate) fn states(&self) -> &[AnimationStateId] {
        &self.states
    }

    pub(crate) fn transitions(&self) -> &[AnimationTransitionId] {
        &self.transitions
    }

    pub(crate) fn primary_state(&self) -> Option<AnimationStateId> {
        self.states.last().copied()
    }

    pub(crate) fn click(&mut self, item: Option<SelectableGraphItem>, toggle: bool) {
        let Some(item) = item else {
            if !toggle {
                self.clear();
            }
            return;
        };
        if !toggle {
            self.clear();
        }
        self.toggle_item(item, toggle);
    }

    pub(crate) fn marquee(&mut self, hits: Vec<GraphHit>, additive: bool) {
        if !additive {
            self.clear();
        }
        for hit in hits {
            match hit {
                GraphHit::State(state_id) => Self::insert_unique(&mut self.states, state_id),
                GraphHit::Transition(transition_id) => {
                    Self::insert_unique(&mut self.transitions, transition_id)
                }
                GraphHit::AnyState => {}
            }
        }
    }

    pub(crate) fn clear(&mut self) {
        self.states.clear();
        self.transitions.clear();
    }

    pub(crate) fn prepare_state_drag(&mut self, state_id: AnimationStateId, additive: bool) {
        if self.states.contains(&state_id) {
            return;
        }
        if !additive {
            self.clear();
        }
        self.states.push(state_id);
    }

    pub(crate) fn select_state(&mut self, state_id: AnimationStateId) {
        self.clear();
        self.states.push(state_id);
    }

    pub(crate) fn select_transition(&mut self, transition_id: AnimationTransitionId) {
        self.clear();
        self.transitions.push(transition_id);
    }

    fn toggle_item(&mut self, item: SelectableGraphItem, toggle: bool) {
        match item {
            SelectableGraphItem::State(state_id) => {
                Self::toggle_value(&mut self.states, state_id, toggle);
            }
            SelectableGraphItem::Transition(transition_id) => {
                Self::toggle_value(&mut self.transitions, transition_id, toggle);
            }
        }
    }

    fn toggle_value<T: PartialEq>(values: &mut Vec<T>, value: T, toggle: bool) {
        if toggle {
            if let Some(index) = values.iter().position(|item| *item == value) {
                values.remove(index);
                return;
            }
        }
        Self::insert_unique(values, value);
    }

    fn insert_unique<T: PartialEq>(values: &mut Vec<T>, value: T) {
        if !values.contains(&value) {
            values.push(value);
        }
    }
}
