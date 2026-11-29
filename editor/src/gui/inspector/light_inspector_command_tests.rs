use crate::app::{Editor, EditorMode};
use crate::commands::editor_command_manager::EditorCommand;
use crate::commands::scene::RemoveComponentCmd;
use crate::editor_global::{reset_services, set_editor, with_editor};
use engine_core::ecs::component_registry::COMPONENTS;
use engine_core::ecs::{AreaLight, DirectionalLight, Glow, PointLight, SpotLight};
use engine_core::worlds::RoomId;

#[test]
fn light_inspector_remove_commands_undo_and_redo_every_light_component() {
    reset_services();
    let mut editor = Editor::default();
    editor.game.add_world(Default::default());
    set_editor(editor);

    for type_name in [
        PointLight::TYPE_NAME,
        SpotLight::TYPE_NAME,
        DirectionalLight::TYPE_NAME,
        AreaLight::TYPE_NAME,
        Glow::TYPE_NAME,
    ] {
        let (entity, snapshot) = with_editor(|editor| {
            let entity = editor.game.ecs.create_entity().finish();
            let registration = COMPONENTS
                .iter()
                .find(|entry| entry.type_name == type_name)
                .expect("light component must be registered");
            (registration.factory)(&mut editor.game.ecs, entity);
            let component = (registration.clone)(&editor.game.ecs, entity);
            (
                entity,
                (registration.to_ron_component)(component.as_ref()),
            )
        });
        let mut command = RemoveComponentCmd::new(
            entity,
            EditorMode::Room(RoomId(1)),
            type_name,
            snapshot,
        );

        command.execute();
        assert!(!has_component(type_name, entity));
        command.undo();
        assert!(has_component(type_name, entity));
        command.execute();
        assert!(!has_component(type_name, entity));
    }

    reset_services();
}

fn has_component(type_name: &str, entity: engine_core::ecs::Entity) -> bool {
    with_editor(|editor| {
        let registration = COMPONENTS
            .iter()
            .find(|entry| entry.type_name == type_name)
            .expect("light component must be registered");
        (registration.has)(&editor.game.ecs, entity)
    })
}
