use super::{DIRECTIONAL_LIGHT_MODULE_TITLE, DirectionalLightModule};
use engine_core::ecs::DirectionalLight;
use engine_core::ecs::inspector::factory::MODULES;
use engine_core::ecs::inspector::module::InspectorModule;

#[test]
fn light_inspector_directional_light_uses_one_registered_removable_custom_inspector() {
    let entries = MODULES
        .iter()
        .filter(|entry| entry.type_name == DirectionalLight::TYPE_NAME)
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, DIRECTIONAL_LIGHT_MODULE_TITLE);
    assert_eq!(
        (entries[0].factory)().body_layout(),
        DirectionalLightModule::default().body_layout()
    );
    let module = DirectionalLightModule::default();
    assert_eq!(module.undo_component_type(), Some(DirectionalLight::TYPE_NAME));
    assert!(module.removable());
}
