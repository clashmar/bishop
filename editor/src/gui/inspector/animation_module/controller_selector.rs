use super::{AnimationModule, MARGIN};
use crate::app::{Editor, EditorMode};
use crate::commands::asset::CreateAnimationControllerCmd;
use crate::commands::scene::context::with_scene_ctx;
use crate::commands::scene::{capture_component_transient_state, UpdateComponentCmd};
use crate::editor_global::{push_command, push_editor_action};
use crate::gui::modals::animation_controller_create::AnimationControllerCreateModal;
use crate::gui::modals::ModalHandler;
use bishop::prelude::{Rect, WgpuContext};
use bishop::{Draw, Text};
use engine_core::animation::controller::AnimationControllerId;
use engine_core::assets::{AssetKey, AssetKind, AssetRegistry};
use engine_core::constants::extensions;
use engine_core::ecs::{Animation, Entity};
use engine_core::storage::path_utils::resources_folder_current;
use std::cell::RefCell;
use std::fmt::{self, Display, Formatter};
use std::io;
use std::path::{Component, Path, PathBuf};
use widgets::constants::{colors, layout};
use widgets::{Button, Dropdown, Widget};

thread_local! {
    static PENDING_CREATE_TARGET: RefCell<Option<(Entity, EditorMode)>> = const { RefCell::new(None) };
}

const SECTION_TOP_PADDING: f32 = layout::WIDGET_PADDING;
const SECTION_TITLE_HEIGHT: f32 = 22.0;
const DROPDOWN_GAP: f32 = layout::WIDGET_PADDING;
const ACTION_GAP: f32 = layout::WIDGET_PADDING;
const ACTION_BUTTON_HEIGHT: f32 = MARGIN + 6.0;
const SECTION_BOTTOM_PADDING: f32 = layout::WIDGET_PADDING * 2.0;
const SELECT_CONTROLLER_LABEL: &str = "Select a controller";
const NO_CONTROLLERS_LABEL: &str = "No controllers available";
pub(super) const AFTER_SECTION_GAP: f32 = layout::WIDGET_PADDING;
pub(super) const BODY_HEIGHT: f32 = SECTION_TOP_PADDING
    + SECTION_TITLE_HEIGHT
    + DROPDOWN_GAP
    + MARGIN
    + ACTION_GAP
    + ACTION_BUTTON_HEIGHT
    + SECTION_BOTTOM_PADDING;

#[derive(Clone)]
struct ControllerOption {
    id: AnimationControllerId,
    label: String,
}

impl Display for ControllerOption {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

impl PartialEq for ControllerOption {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// Values needed to assign and display a controller on an animation.
pub(super) struct ControllerSelectorInput<'a> {
    /// Entity whose Animation component is being edited.
    pub(super) entity: Entity,
    /// Current authored and transient Animation state.
    pub(super) animation: &'a Animation,
    /// Registered controller identities and resource paths.
    pub(super) asset_registry: &'a AssetRegistry,
    /// Whether inspector interactions are currently blocked.
    pub(super) blocked: bool,
}

pub(super) fn draw(
    ctx: &mut WgpuContext,
    module: &mut AnimationModule,
    rect: Rect,
    y: f32,
    input: ControllerSelectorInput<'_>,
) {
    let ControllerSelectorInput {
        entity,
        animation,
        asset_registry,
        blocked,
    } = input;
    let mut controllers: Vec<_> = asset_registry
        .records()
        .iter()
        .filter_map(|(key, record)| match key {
            AssetKey::AnimationController(id) => record
                .path
                .file_stem()
                .map(|name| (*id, name.to_string_lossy().into_owned())),
            _ => None,
        })
        .collect();
    controllers.sort_by(|left, right| {
        left.1.cmp(&right.1).then_with(|| left.0.cmp(&right.0))
    });

    let controller_options: Vec<_> = controllers
        .into_iter()
        .map(|(id, label)| ControllerOption { id, label })
        .collect();
    let selected_label = selection_label(animation.controller, &controller_options);

    let content_x = rect.x + layout::WIDGET_PADDING;
    let content_right = rect.x + rect.w - layout::WIDGET_PADDING;
    let title_y = y + SECTION_TOP_PADDING;
    ctx.draw_line(
        content_x,
        y + SECTION_TOP_PADDING / 2.0,
        content_right,
        y + SECTION_TOP_PADDING / 2.0,
        1.0,
        colors::DEFAULT_TEXT_MUTED_COLOR,
    );
    ctx.draw_text(
        "Controller",
        content_x,
        title_y + SECTION_TITLE_HEIGHT - 3.0,
        16.0,
        colors::DEFAULT_TEXT_COLOR,
    );
    let dropdown_y = title_y + SECTION_TITLE_HEIGHT + DROPDOWN_GAP;
    let dropdown_rect = Rect::new(content_x, dropdown_y, content_right - content_x, MARGIN);
    let selected = Dropdown::new(
        module.controller_dropdown_id,
        dropdown_rect,
        &selected_label,
        &controller_options,
        |option| option.label.clone(),
    )
    .filterable()
    .list_width(dropdown_rect.w)
    .truncate_trigger_text()
    .suppressed(blocked)
    .blocked(controller_options.is_empty())
    .show(ctx);
    if let Some(selected) = selected {
        if animation.controller != Some(selected.id) {
            queue_assignment(entity, Some(selected.id));
        }
    }

    let button_y = dropdown_y + MARGIN + ACTION_GAP;
    let button_gap = layout::WIDGET_PADDING;
    let button_width = (content_right - content_x - button_gap * 2.0) / 3.0;
    let open_rect = Rect::new(content_x, button_y, button_width, ACTION_BUTTON_HEIGHT);
    let create_rect = Rect::new(
        content_x + button_width + button_gap,
        button_y,
        button_width,
        ACTION_BUTTON_HEIGHT,
    );
    let clear_rect = Rect::new(
        content_x + (button_width + button_gap) * 2.0,
        button_y,
        button_width,
        ACTION_BUTTON_HEIGHT,
    );

    if Button::new(open_rect, "Open")
        .interaction_id(module.open_controller_id)
        .suppressed(blocked)
        .blocked(animation.controller.is_none())
        .show(ctx)
    {
        if let Some(controller_id) = animation.controller {
            queue_controller_open(controller_id);
        }
    }

    if Button::new(create_rect, "Create")
        .interaction_id(module.create_controller_id)
        .suppressed(blocked)
        .show(ctx)
    {
        push_editor_action(move |editor| {
            PENDING_CREATE_TARGET.with(|target| {
                *target.borrow_mut() = Some((entity, editor.mode));
            });
        });
    }

    if Button::new(clear_rect, "Clear")
        .interaction_id(module.clear_controller_id)
        .suppressed(blocked)
        .blocked(animation.controller.is_none())
        .show(ctx)
        && animation.controller.is_some()
    {
        queue_assignment(entity, None);
    }

    ctx.draw_line(
        content_x,
        y + BODY_HEIGHT - SECTION_BOTTOM_PADDING / 2.0,
        content_right,
        y + BODY_HEIGHT - SECTION_BOTTOM_PADDING / 2.0,
        1.0,
        colors::DEFAULT_TEXT_MUTED_COLOR,
    );
}

fn selection_label(
    controller: Option<AnimationControllerId>,
    options: &[ControllerOption],
) -> String {
    controller
        .and_then(|id| {
            options
                .iter()
                .find(|option| option.id == id)
                .map(|option| option.label.clone())
        })
        .or_else(|| controller.map(|id| format!("Missing controller ({})", id.0)))
        .unwrap_or_else(|| {
            let label = if options.is_empty() {
                NO_CONTROLLERS_LABEL
            } else {
                SELECT_CONTROLLER_LABEL
            };
            label.to_owned()
        })
}

/// Displays the prompt for the pending controller-creation request.
pub(crate) fn open_requested_prompt(editor: &mut Editor, ctx: &WgpuContext) {
    let target = PENDING_CREATE_TARGET.with(|pending| pending.borrow_mut().take());
    let Some(target) = target else {
        return;
    };

    crate::gui::modals::animation_controller_create::set_target(target);
    AnimationControllerCreateModal.open(editor, ctx);
}

pub(super) fn queue_controller_open(controller_id: AnimationControllerId) {
    push_editor_action(move |editor| {
        let _ = editor.open_animation_controller(controller_id);
    });
}

pub(super) fn assignment_command(
    entity: Entity,
    mode: EditorMode,
    animation: &Animation,
    controller: Option<AnimationControllerId>,
) -> io::Result<UpdateComponentCmd> {
    let old_ron = ron::to_string(animation).map_err(io::Error::other)?;
    let old_transient_state =
        capture_component_transient_state(Animation::TYPE_NAME, animation);

    let mut updated = animation.clone();
    updated.controller = controller;
    updated.controller_runtime = None;
    updated.controller_override = false;
    updated.controller_diagnostic = None;
    let new_ron = ron::to_string(&updated).map_err(io::Error::other)?;
    let new_transient_state =
        capture_component_transient_state(Animation::TYPE_NAME, &updated);

    Ok(UpdateComponentCmd::new(
        entity,
        mode,
        Animation::TYPE_NAME,
        old_ron,
        new_ron,
        old_transient_state,
        new_transient_state,
    ))
}

/// Builds one command that creates and assigns a controller asset.
pub(crate) fn create_controller_command(
    file_name: impl AsRef<Path>,
    entity: Entity,
    mode: EditorMode,
    animation: &Animation,
) -> io::Result<CreateAnimationControllerCmd> {
    CreateAnimationControllerCmd::new(file_name)?.with_assignment(entity, mode, animation.clone())
}

fn queue_assignment(entity: Entity, controller: Option<AnimationControllerId>) {
    push_editor_action(move |editor| {
        let mode = editor.mode;
        let animation = with_scene_ctx(editor, mode, |context| {
            context.ecs().get::<Animation>(entity).cloned()
        });
        match animation {
            Some(animation) => match assignment_command(entity, mode, &animation, controller) {
                Ok(command) => push_command(Box::new(command)),
                Err(error) => {
                    editor.toast = Some(engine_core::ui::Toast::new(error.to_string(), 3.0));
                }
            },
            None => {
                editor.toast = Some(engine_core::ui::Toast::new(
                    "The selected Animation component is no longer available",
                    3.0,
                ));
            }
        }
    });
}

/// Validates a prompt value and returns its resource-relative filename.
pub(crate) fn controller_file_name(
    name: &str,
    asset_registry: &AssetRegistry,
) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Controller name cannot be empty".to_owned());
    }
    if name.contains('/') || name.contains('\\') {
        return Err("Controller names cannot contain path separators".to_owned());
    }
    if Path::new(name)
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("Controller name is invalid".to_owned());
    }

    let file_name = if Path::new(name).extension().and_then(|value| value.to_str())
        == Some(extensions::ANIMATOR)
    {
        name.to_owned()
    } else {
        format!("{name}.{}", extensions::ANIMATOR)
    };
    let relative_path = AssetRegistry::asset_folder(AssetKind::AnimationController).join(&file_name);
    if asset_registry.key_for_path(&relative_path).is_some()
        || resources_folder_current().join(&relative_path).exists()
    {
        return Err("An animation controller with that name already exists".to_owned());
    }

    Ok(PathBuf::from(file_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controller_selection_without_registered_assets_indicates_none_are_available() {
        assert_eq!(selection_label(None, &[]), NO_CONTROLLERS_LABEL);
    }

    #[test]
    fn controller_selection_with_registered_assets_prompts_for_a_choice() {
        let options = [ControllerOption {
            id: AnimationControllerId(1),
            label: "Player".to_owned(),
        }];

        assert_eq!(selection_label(None, &options), SELECT_CONTROLLER_LABEL);
    }
}
