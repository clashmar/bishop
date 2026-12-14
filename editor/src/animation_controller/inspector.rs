use crate::animation_controller::condition_editor;
use crate::animation_controller::property_controls::{
    self, ROW_GAP, ROW_HEIGHT, StatePropertiesContext,
};
use crate::animation_controller::property_edit::{apply_property_edit, ControllerPropertyEdit};
use crate::commands::animation_controller::EditAnimationControllerCmd;
use crate::editor_global::push_command;
use crate::gui::field_layout::INSPECTOR_CONTENT_INSET;
use crate::gui::gui_constants;
use crate::gui::properties::collapsible::CollapsiblePropertyModule;
use crate::gui::properties::PropertyModule;
use crate::gui::widgets::menu_widgets::menu_button;
use crate::shared::scene_ui::inspector::{InspectorContent, InspectorContext, InspectorOutput};
use bishop::prelude::{Rect, WgpuContext};
use bishop::Text;
use engine_core::animation::controller::{
    AnimationController, AnimationControllerId, AnimationStateId, AnimationTransitionId,
    AnimationControllerValidationIssue,
    AnimationControllerValidationLocation,
};
use engine_core::ecs::inspector::layout::InspectorBodyLayout;
use engine_core::game::GameCtxMut;
use widgets::constants::{colors, layout};

/// Properties shown in the shared inspector for an open animation controller.
pub struct AnimationControllerProperties {
    controller_id: Option<AnimationControllerId>,
    controller: Option<AnimationController>,
    selected_state: Option<AnimationStateId>,
    selected_transition: Option<AnimationTransitionId>,
    issues: Vec<AnimationControllerValidationIssue>,
    message_heights: Vec<f32>,
    add_state_requested: bool,
    add_state_button_rect: Option<Rect>,
    details: CollapsiblePropertyModule<(), ControllerDetailsModule>,
}

impl AnimationControllerProperties {
    /// Creates the animation-controller properties pane.
    pub fn new() -> Self {
        Self {
            controller_id: None,
            controller: None,
            selected_state: None,
            selected_transition: None,
            issues: Vec::new(),
            message_heights: Vec::new(),
            add_state_requested: false,
            add_state_button_rect: None,
            details: CollapsiblePropertyModule::new(ControllerDetailsModule::new()),
        }
    }

    pub(crate) fn set_context(
        &mut self,
        controller_id: AnimationControllerId,
        controller: &AnimationController,
        selected_state: Option<AnimationStateId>,
        selected_transition: Option<AnimationTransitionId>,
        issues: Vec<AnimationControllerValidationIssue>,
    ) {
        self.controller_id = Some(controller_id);
        self.controller = Some(controller.clone());
        self.selected_state = selected_state;
        self.selected_transition = selected_transition;
        self.issues = issues;
        self.details.inner_mut().set_context(
            controller_id,
            controller,
            selected_state,
            selected_transition,
        );
        self.message_heights.resize(
            self.visible_issues().len(),
            layout::FIELD_TEXT_SIZE_16 - 2.0,
        );
    }

    fn has_details(&self) -> bool {
        self.selected_state.is_some() || self.selected_transition.is_some()
    }

    pub(crate) fn take_add_state_request(&mut self) -> bool {
        std::mem::take(&mut self.add_state_requested)
    }

    fn visible_issues(&self) -> Vec<AnimationControllerValidationIssue> {
        if self.selected_state.is_none() && self.selected_transition.is_none() {
            return Vec::new();
        }
        self.issues
            .iter()
            .filter(|issue| {
                issue_matches_selection(issue, self.selected_state, self.selected_transition)
            })
            .cloned()
            .collect()
    }
}

impl Default for AnimationControllerProperties {
    fn default() -> Self {
        Self::new()
    }
}

impl InspectorContent for AnimationControllerProperties {
    fn header_height(&self) -> f32 {
        gui_constants::inspector::HEADER_HEIGHT
    }

    fn draw_header(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        blocked: bool,
        _game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) -> InspectorOutput {
        self.add_state_button_rect = None;
        self.add_state_requested = false;
        if self.controller_id.is_none() {
            return InspectorOutput::default();
        }

        let label = "+State";
        let width = ctx.measure_text(label, layout::HEADER_FONT_SIZE_20).width
            + layout::WIDGET_PADDING * 2.0;
        let button_rect = Rect::new(
            rect.x + rect.w - width - gui_constants::INSET,
            rect.y + gui_constants::inspector::HEADER_BUTTON_Y,
            width,
            gui_constants::BTN_HEIGHT,
        );
        self.add_state_button_rect = Some(button_rect);
        self.add_state_requested = menu_button(ctx, button_rect, label, false, blocked);
        InspectorOutput::default()
    }

    fn interactive_rects(&self) -> Vec<Rect> {
        self.add_state_button_rect.into_iter().collect()
    }

    fn clear_interactive_rects(&mut self) {
        self.add_state_button_rect = None;
    }

    fn has_collapsible_modules(&self) -> bool {
        true
    }

    fn collapse_all(&mut self) {
        self.details.set_expanded(false);
    }

    fn draw_modules(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        blocked: bool,
        game_ctx: &mut GameCtxMut,
        insp_ctx: &InspectorContext,
    ) -> InspectorOutput {
        if self.controller_id.is_none() {
            ctx.draw_text(
                "No controller is open",
                rect.x + INSPECTOR_CONTENT_INSET,
                rect.y + INSPECTOR_CONTENT_INSET + layout::FIELD_TEXT_SIZE_16,
                layout::FIELD_TEXT_SIZE_16,
                colors::DEFAULT_TEXT_COLOR,
            );
            return InspectorOutput::default();
        }

        let mut output = InspectorOutput::default();
        let mut target = ();
        let content_x = rect.x + INSPECTOR_CONTENT_INSET;
        let content_width = rect.w - INSPECTOR_CONTENT_INSET * 2.0;
        let mut y = rect.y + INSPECTOR_CONTENT_INSET;

        if self.has_details() {
            self.details.inner_mut().set_blocked(blocked);
            let details_rect = Rect::new(
                content_x,
                y,
                content_width,
                self.details.height(),
            );
            let previous_expansion = self.details.expansion_state();
            self.details
                .draw(ctx, details_rect, &mut target, game_ctx, insp_ctx);
            output.expanded_module_rect = self
                .details
                .expansion_reveal_rect(previous_expansion, details_rect);
            y += self.details.height() + layout::WIDGET_SPACING;
        } else {
            ctx.draw_text(
                "Select a state or transition",
                content_x,
                y + layout::FIELD_TEXT_SIZE_16,
                layout::FIELD_TEXT_SIZE_16,
                colors::DEFAULT_TEXT_MUTED_COLOR,
            );
            y += ROW_HEIGHT + layout::WIDGET_SPACING;
        }

        for (index, issue) in self.visible_issues().iter().enumerate() {
            let message = capitalize_first(&issue.message);
            let message_height = ctx.draw_text_wrapped(
                &message,
                content_x,
                y,
                layout::FIELD_TEXT_SIZE_16 - 2.0,
                colors::DEFAULT_DANGER_COLOR,
                content_width,
            );
            if let Some(stored_height) = self.message_heights.get_mut(index) {
                *stored_height = message_height;
            }
            y += message_height + layout::WIDGET_SPACING;
        }

        if let Some(edit) = self.details.inner_mut().take_edit() {
            let Some(before) = self.controller.as_ref().cloned() else {
                return output;
            };
            match apply_property_edit(&before, edit) {
                Ok(after) if after != before => {
                    if let Some(controller_id) = self.controller_id {
                        push_command(Box::new(EditAnimationControllerCmd::new(
                            controller_id,
                            before,
                            after,
                        )));
                    }
                }
                Ok(_) => {}
                Err(error) => crate::editor_global::push_toast(
                    format!("Animation controller property edit failed: {error}"),
                    3.0,
                ),
            }
        }

        output
    }

    fn total_content_height(
        &self,
        _game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) -> f32 {
        let mut height = INSPECTOR_CONTENT_INSET * 2.0;
        if self.has_details() {
            height += self.details.height() + layout::WIDGET_SPACING;
        } else {
            height += ROW_HEIGHT + layout::WIDGET_SPACING;
        }
        let issue_count = self.visible_issues().len();
        if issue_count > 0 {
            height += self.message_heights.iter().sum::<f32>();
            height += (issue_count - 1) as f32 * layout::WIDGET_SPACING;
        }
        height
    }
}

struct ControllerDetailsModule {
    controller_id: Option<AnimationControllerId>,
    controller: Option<AnimationController>,
    selected_state: Option<AnimationStateId>,
    selected_transition: Option<AnimationTransitionId>,
    pending_edit: Option<ControllerPropertyEdit>,
    blocked: bool,
}

impl ControllerDetailsModule {
    fn new() -> Self {
        Self {
            controller_id: None,
            controller: None,
            selected_state: None,
            selected_transition: None,
            pending_edit: None,
            blocked: false,
        }
    }

    fn set_context(
        &mut self,
        controller_id: AnimationControllerId,
        controller: &AnimationController,
        selected_state: Option<AnimationStateId>,
        selected_transition: Option<AnimationTransitionId>,
    ) {
        self.controller_id = Some(controller_id);
        self.controller = Some(controller.clone());
        self.selected_state = selected_state;
        self.selected_transition = selected_transition;
    }

    fn take_edit(&mut self) -> Option<ControllerPropertyEdit> {
        self.pending_edit.take()
    }

    fn set_blocked(&mut self, blocked: bool) {
        self.blocked = blocked;
    }
}

impl PropertyModule<()> for ControllerDetailsModule {
    fn draw(
        &mut self,
        ctx: &mut WgpuContext,
        rect: Rect,
        _target: &mut (),
        game_ctx: &mut GameCtxMut,
        _insp_ctx: &InspectorContext,
    ) {
        self.pending_edit = None;
        let (Some(controller_id), Some(controller)) = (self.controller_id, self.controller.as_ref())
        else {
            return;
        };
        if let Some(state_id) = self.selected_state {
            if let Some(state) = controller.states.iter().find(|state| state.id == state_id) {
                self.pending_edit = property_controls::draw_state_properties(
                    ctx,
                    Rect::new(rect.x, rect.y + ROW_GAP, rect.w, rect.h - ROW_GAP),
                    StatePropertiesContext {
                        state_id,
                        clip: &state.clip,
                        playback: state.playback,
                        controller_id,
                        ecs: game_ctx.ecs,
                        blocked: self.blocked,
                    },
                );
            }
        } else if let Some(transition_id) = self.selected_transition {
            if let Some(transition) = controller
                .transitions
                .iter()
                .find(|transition| transition.id == transition_id)
            {
                self.pending_edit = property_controls::draw_transition_properties(
                    ctx,
                    Rect::new(rect.x, rect.y + ROW_GAP, rect.w, rect.h - ROW_GAP),
                    controller,
                    transition,
                    self.blocked,
                );
            }
        }
    }

    fn body_layout(&self) -> InspectorBodyLayout {
        let content_height = if self.selected_state.is_some() {
            ROW_HEIGHT * 2.0 + ROW_GAP
        } else if let Some(transition_id) = self.selected_transition {
            self.controller.as_ref().map_or(ROW_HEIGHT, |controller| {
                controller
                    .transitions
                    .iter()
                    .find(|transition| transition.id == transition_id)
                    .map_or(ROW_HEIGHT, |transition| {
                        ROW_HEIGHT * 4.0
                            + ROW_GAP * 4.0
                            + condition_editor::editor_height(controller, transition)
                    })
            })
        } else {
            0.0
        };
        InspectorBodyLayout::new()
            .padding(ROW_GAP, ROW_GAP)
            .block(content_height)
    }

    fn title(&self) -> &str {
        "Properties"
    }
}

fn capitalize_first(message: &str) -> String {
    let mut characters = message.chars();
    let Some(first) = characters.next() else {
        return String::new();
    };
    first.to_uppercase().chain(characters).collect()
}

fn issue_matches_selection(
    issue: &AnimationControllerValidationIssue,
    selected_state: Option<AnimationStateId>,
    selected_transition: Option<AnimationTransitionId>,
) -> bool {
    match (issue.location, selected_state, selected_transition) {
        (
            AnimationControllerValidationLocation::State(state_id)
            | AnimationControllerValidationLocation::StateClip(state_id),
            Some(selected),
            _,
        ) => state_id == selected,
        (
            AnimationControllerValidationLocation::Transition(transition_id)
            | AnimationControllerValidationLocation::TransitionSource(transition_id)
            | AnimationControllerValidationLocation::TransitionTarget(transition_id)
            | AnimationControllerValidationLocation::Condition { transition_id, .. }
            | AnimationControllerValidationLocation::ConditionComponent { transition_id, .. }
            | AnimationControllerValidationLocation::ConditionField { transition_id, .. }
            | AnimationControllerValidationLocation::ConditionOperand { transition_id, .. },
            _,
            Some(selected),
        ) => transition_id == selected,
        (AnimationControllerValidationLocation::EntryState, Some(_), _) => true,
        _ => selected_state.is_none() && selected_transition.is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_messages_are_capitalized_without_changing_the_remainder() {
        assert_eq!(capitalize_first("invalid target state"), "Invalid target state");
        assert_eq!(capitalize_first(""), "");
    }

    #[test]
    fn validation_feedback_is_scoped_to_the_selected_transition() {
        let first_id = AnimationTransitionId(1);
        let second_id = AnimationTransitionId(2);
        let controller = AnimationController {
            entry_state: AnimationStateId(1),
            any_state_position: Default::default(),
            states: Vec::new(),
            transitions: Vec::new(),
        };
        let issues = vec![
            AnimationControllerValidationIssue::new(
                AnimationControllerValidationLocation::Transition(first_id),
                "selected transition error",
            ),
            AnimationControllerValidationIssue::new(
                AnimationControllerValidationLocation::Transition(second_id),
                "other transition error",
            ),
        ];
        let mut properties = AnimationControllerProperties::new();

        properties.set_context(
            AnimationControllerId(1),
            &controller,
            None,
            Some(first_id),
            issues.clone(),
        );
        assert_eq!(
            properties
                .visible_issues()
                .iter()
                .map(|issue| issue.message.as_str())
                .collect::<Vec<_>>(),
            ["selected transition error"]
        );

        properties.set_context(AnimationControllerId(1), &controller, None, None, issues);
        assert!(properties.visible_issues().is_empty());
    }
}
