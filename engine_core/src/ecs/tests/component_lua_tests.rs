use crate::ecs::component_registry::LuaSchema;
use crate::ecs::Animation;
use ecs_component::ecs_component;
use mlua::{Lua, Value};
use serde::{Deserialize, Serialize};

#[ecs_component(lua_api = false)]
#[derive(Clone, Default, Serialize, Deserialize)]
struct LuaFieldVisibility {
    visible: bool,
    #[ecs_component(skip_lua)]
    runtime: bool,
}

#[test]
fn skipped_runtime_fields_are_hidden_and_defaulted_in_lua_conversion(
) -> Result<(), Box<dyn std::error::Error>> {
    let registry = LuaFieldVisibility::__component_registry();
    assert_eq!(LuaFieldVisibility::lua_schema(), &[("visible", "boolean")]);

    let lua = Lua::new();
    let component = LuaFieldVisibility {
        visible: true,
        runtime: true,
    };
    let value = (registry.to_lua)(&lua, &component)?;
    let Value::Table(table) = value else {
        return Err("named component conversion should produce a Lua table".into());
    };
    assert!(table.get::<bool>("visible")?);
    assert!(matches!(table.get::<Value>("runtime")?, Value::Nil));

    let input = lua.create_table()?;
    input.set("visible", false)?;
    let restored = (registry.from_lua)(&lua, Value::Table(input))?;
    let restored = restored.downcast_ref::<LuaFieldVisibility>().ok_or(
        "component conversion should preserve the generated component type",
    )?;
    assert!(!restored.visible);
    assert!(!restored.runtime);

    let animation_fields = Animation::lua_schema();
    assert!(animation_fields.iter().any(|(name, _)| *name == "controller"));
    for runtime_field in [
        "controller_runtime",
        "controller_override",
        "controller_diagnostic",
    ] {
        assert!(!animation_fields
            .iter()
            .any(|(name, _)| *name == runtime_field));
    }
    Ok(())
}
