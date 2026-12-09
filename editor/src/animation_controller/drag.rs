use bishop::prelude::Vec2;
use engine_core::animation::controller::{
    ControllerNodePosition, TransitionSource,
};

use crate::commands::animation_controller::graph_operations::{GraphEdit, GraphNodeId};

use super::geometry::GraphNode;

#[derive(Clone, Copy)]
pub(crate) struct ConnectionPreview {
    pub(crate) source: TransitionSource,
    pub(crate) start: Vec2,
    pub(crate) end: Vec2,
}

#[derive(Clone)]
pub(crate) struct NodeDrag {
    start_graph: Vec2,
    original_positions: Vec<(GraphNode, ControllerNodePosition)>,
    pub(crate) preview_positions: Vec<(GraphNode, ControllerNodePosition)>,
}

impl NodeDrag {
    pub(crate) fn new(
        start_graph: Vec2,
        positions: Vec<(GraphNode, ControllerNodePosition)>,
    ) -> Self {
        Self {
            start_graph,
            original_positions: positions.clone(),
            preview_positions: positions,
        }
    }

    pub(crate) fn update(&mut self, current_graph: Vec2) {
        let delta = current_graph - self.start_graph;
        self.preview_positions = self
            .original_positions
            .iter()
            .map(|(node, position)| {
                (
                    *node,
                    ControllerNodePosition {
                        x: position.x + delta.x,
                        y: position.y + delta.y,
                    },
                )
            })
            .collect();
    }

    pub(crate) fn did_move(&self) -> bool {
        self.preview_positions
            .iter()
            .zip(&self.original_positions)
            .any(|(preview, original)| preview.1 != original.1)
    }

    pub(crate) fn finish(self) -> GraphEdit {
        GraphEdit::MoveNodes {
            positions: self
                .preview_positions
                .into_iter()
                .map(|(node, position)| {
                    let node_id = match node {
                        GraphNode::AnyState => GraphNodeId::AnyState,
                        GraphNode::State(state_id) => GraphNodeId::State(state_id),
                    };
                    (node_id, position)
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::animation::controller::AnimationStateId;

    #[test]
    fn animation_controller_edit_command_drag_preview_commits_one_batch_position_edit() {
        let start = Vec2::new(10.0, 20.0);
        let mut drag = NodeDrag::new(
            start,
            vec![
                (
                    GraphNode::State(AnimationStateId(1)),
                    ControllerNodePosition { x: 0.0, y: 0.0 },
                ),
                (
                    GraphNode::AnyState,
                    ControllerNodePosition { x: -100.0, y: 0.0 },
                ),
            ],
        );
        assert!(!drag.did_move());
        drag.update(Vec2::new(25.0, 30.0));

        assert!(drag.did_move());
        assert_eq!(drag.original_positions[0].1.x, 0.0);
        assert_eq!(
            drag.preview_positions[0].1,
            ControllerNodePosition { x: 15.0, y: 10.0 }
        );
        match drag.finish() {
            GraphEdit::MoveNodes { positions } => assert_eq!(positions.len(), 2),
            _ => panic!("drag release must produce one batch-position edit"),
        }
    }
}
