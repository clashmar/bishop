use crate::ecs::reflect_field::{
    ConditionFieldDescriptor, ConditionFieldType, ConditionFieldValue, FieldInfo, Reflect,
    ReflectField,
};
use ecs_component::ecs_component;
use serde::{Deserialize, Serialize};

const GROUNDED_FIELD: &str = "grounded";

#[ecs_component(condition_reflection)]
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Grounded(#[serde(skip)] pub bool);

impl Reflect for Grounded {
    fn fields(&mut self) -> Vec<FieldInfo<'_>> {
        vec![bool::field_info(&mut self.0, GROUNDED_FIELD)]
    }

    fn condition_field(&self, name: &str) -> Option<ConditionFieldValue<'_>> {
        match name {
            GROUNDED_FIELD => Some(ConditionFieldValue::Bool(self.0)),
            _ => None,
        }
    }

    fn condition_fields() -> &'static [ConditionFieldDescriptor] {
        static FIELDS: [ConditionFieldDescriptor; 1] = [ConditionFieldDescriptor {
            name: GROUNDED_FIELD,
            value_type: ConditionFieldType::Bool,
        }];
        &FIELDS
    }
}
