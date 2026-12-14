use super::{SPOT_LIGHT_MODULE_TITLE, SpotLightModule};
use engine_core::ecs::SpotLight;
use engine_core::ecs::inspector::factory::MODULES;
use engine_core::ecs::inspector::module::InspectorModule;

#[test]
fn light_inspector_spot_light_uses_one_registered_removable_custom_inspector() {
    let entries = MODULES
        .iter()
        .filter(|entry| entry.type_name == SpotLight::TYPE_NAME)
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, SPOT_LIGHT_MODULE_TITLE);
    assert_eq!(
        (entries[0].factory)().body_layout(),
        SpotLightModule::default().body_layout()
    );
    let module = SpotLightModule::default();
    assert_eq!(module.undo_component_type(), Some(SpotLight::TYPE_NAME));
    assert!(module.removable());
}
