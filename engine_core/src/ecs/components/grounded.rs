use ecs_component::ecs_component;
use reflect_derive::Reflect;
use serde::{Deserialize, Serialize};

#[ecs_component(condition_reflection)]
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, Reflect)]
pub struct Grounded(#[serde(skip)] pub bool);
