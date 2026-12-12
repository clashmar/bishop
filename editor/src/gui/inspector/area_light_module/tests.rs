use super::{AREA_LIGHT_MODULE_TITLE, AreaLightModule};
use engine_core::ecs::AreaLight;
use engine_core::ecs::inspector::factory::MODULES;
use engine_core::ecs::inspector::module::InspectorModule;

#[test]
fn light_inspector_area_light_uses_one_registered_removable_custom_inspector() {
    let entries = MODULES
        .iter()
        .filter(|entry| entry.type_name == AreaLight::TYPE_NAME)
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, AREA_LIGHT_MODULE_TITLE);
    assert_eq!(
        (entries[0].factory)().body_layout(),
        AreaLightModule::default().body_layout()
    );
    let module = AreaLightModule::default();
    assert_eq!(module.undo_component_type(), Some(AreaLight::TYPE_NAME));
    assert!(module.removable());
}
