use crate::animation::controller::{
    AnimationController, AnimationControllerDiagnostic, AnimationControllerId, AnimationTransition,
    ComparisonOperator, ConditionValue, ControllerPlayback, TransitionCondition, TransitionSource,
};
use crate::animation::clips::ClipDef;
use crate::animation::ClipId;
use crate::assets::{AssetKey, AssetRegistry};
use crate::ecs::component_registry::{COMPONENTS, ConditionFieldReader};
use crate::ecs::reflect_field::ConditionFieldType;
use crate::storage::ResourceSource;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Owns cached controller definitions and load diagnostics.
#[derive(Debug, Default)]
pub struct AnimationControllerManager {
    cache: HashMap<AnimationControllerId, Result<CompiledController, AnimationControllerDiagnostic>>,
}

/// A validated controller definition and its registered resource path.
#[derive(Clone, Debug)]
pub struct CompiledController {
    /// Parsed controller data used by runtime evaluation.
    pub definition: AnimationController,
    /// Ordered transitions with condition readers resolved at load time.
    pub transitions: Vec<CompiledTransition>,
    resource_path: PathBuf,
    controller_id: AnimationControllerId,
}

/// One authored transition and its compiled runtime conditions.
#[derive(Clone, Debug)]
pub struct CompiledTransition {
    /// Authored source, destination, and re-entry policy.
    pub transition: AnimationTransition,
    /// Conditions evaluated in serialized order.
    pub conditions: Vec<CompiledCondition>,
}

/// One condition whose component field callback is resolved at load time.
#[derive(Clone, Debug)]
pub enum CompiledCondition {
    /// Compares a reflected field using its registered callback.
    ComponentField {
        /// Callback that reads the field without cloning its component.
        reader: ConditionFieldReader,
        /// Name of the reflected field.
        field_name: String,
        /// Authored comparison operation.
        operator: ComparisonOperator,
        /// Authored expected value.
        value: ConditionValue,
        /// Rust enum type, when the operand is an enum variant.
        enum_type: Option<&'static str>,
    },
    /// Passes when the active controller state's one-shot clip has finished.
    ClipFinished,
}

impl AnimationControllerManager {
    /// Loads a controller once and returns its cached definition or diagnostic.
    pub fn get_or_load(
        &mut self,
        id: AnimationControllerId,
        registry: &AssetRegistry,
        source: Option<&ResourceSource>,
    ) -> Result<&CompiledController, &AnimationControllerDiagnostic> {
        match self
            .cache
            .entry(id)
            .or_insert_with(|| Self::load(id, registry, source))
        {
            Ok(controller) => Ok(controller),
            Err(diagnostic) => Err(diagnostic),
        }
    }

    /// Removes one cached controller so it can be loaded again.
    pub fn invalidate(&mut self, id: AnimationControllerId) {
        self.cache.remove(&id);
    }

    /// Removes all cached controllers and diagnostics.
    pub fn clear(&mut self) {
        self.cache.clear();
    }

    fn load(
        id: AnimationControllerId,
        registry: &AssetRegistry,
        source: Option<&ResourceSource>,
    ) -> Result<CompiledController, AnimationControllerDiagnostic> {
        let record = registry.record(AssetKey::AnimationController(id));
        let Some(record) = record else {
            return Err(diagnostic(id, None, "controller is not registered"));
        };
        let resource_path = record.path.clone();
        let Some(source) = source else {
            return Err(diagnostic(
                id,
                Some(resource_path),
                "controller resource source is unavailable",
            ));
        };
        let bytes = source.read_required(&resource_path).map_err(|error| {
            diagnostic(id, Some(resource_path.clone()), error.to_string())
        })?;
        let contents = std::str::from_utf8(&bytes).map_err(|error| {
            diagnostic(
                id,
                Some(resource_path.clone()),
                format!("controller resource is not UTF-8: {error}"),
            )
        })?;
        let definition: AnimationController = ron::from_str(contents).map_err(|error| {
            diagnostic(
                id,
                Some(resource_path.clone()),
                format!("controller RON is invalid: {error}"),
            )
        })?;
        validate_definition(id, &resource_path, &definition)?;
        let transitions = compile_transitions(id, &resource_path, &definition)?;

        Ok(CompiledController {
            definition,
            transitions,
            resource_path,
            controller_id: id,
        })
    }
}

impl CompiledController {
    /// Returns the registered asset identifier for this controller.
    pub fn controller_id(&self) -> AnimationControllerId {
        self.controller_id
    }

    /// Creates a path-bearing diagnostic for a runtime controller failure.
    pub(crate) fn diagnostic(&self, message: impl Into<String>) -> AnimationControllerDiagnostic {
        diagnostic(
            self.controller_id,
            Some(self.resource_path.clone()),
            message,
        )
    }

    /// Checks that each state's clip exists on the controlled Animation component.
    pub fn validate_clips(
        &self,
        clips: &HashMap<ClipId, ClipDef>,
    ) -> Result<(), AnimationControllerDiagnostic> {
        for state in &self.definition.states {
            if !clips.contains_key(&state.clip) {
                return Err(diagnostic(
                    self.controller_id,
                    Some(self.resource_path.clone()),
                    format!(
                        "state '{}' references missing animation clip '{}'",
                        state.name, state.clip
                    ),
                ));
            }
        }

        Ok(())
    }
}

fn compile_transitions(
    id: AnimationControllerId,
    resource_path: &Path,
    definition: &AnimationController,
) -> Result<Vec<CompiledTransition>, AnimationControllerDiagnostic> {
    definition
        .transitions
        .iter()
        .map(|transition| {
            let conditions = transition
                .conditions
                .iter()
                .map(|condition| compile_condition(id, resource_path, condition))
                .collect::<Result<_, _>>()?;
            Ok(CompiledTransition {
                transition: transition.clone(),
                conditions,
            })
        })
        .collect()
}

fn compile_condition(
    id: AnimationControllerId,
    resource_path: &Path,
    condition: &TransitionCondition,
) -> Result<CompiledCondition, AnimationControllerDiagnostic> {
    let TransitionCondition::ComponentField {
        component_type,
        field_name,
        operator,
        value,
    } = condition
    else {
        return Ok(CompiledCondition::ClipFinished);
    };

    let Some(registry) = COMPONENTS
        .iter()
        .find(|registry| registry.type_name == component_type)
    else {
        return Err(diagnostic(
            id,
            Some(resource_path.to_path_buf()),
            format!("condition references unregistered component '{component_type}'"),
        ));
    };
    let (Some(reader), Some(schema)) = (registry.condition_field, registry.condition_fields) else {
        return Err(diagnostic(
            id,
            Some(resource_path.to_path_buf()),
            format!("component '{component_type}' does not expose condition fields"),
        ));
    };
    let Some(field) = schema().iter().find(|field| field.name == field_name) else {
        return Err(diagnostic(
            id,
            Some(resource_path.to_path_buf()),
            format!("component '{component_type}' has no condition field '{field_name}'"),
        ));
    };
    let enum_type = validate_condition_operand(
        id,
        resource_path,
        component_type,
        field_name,
        field.value_type,
        *operator,
        value,
    )?;

    Ok(CompiledCondition::ComponentField {
        reader,
        field_name: field_name.clone(),
        operator: *operator,
        value: value.clone(),
        enum_type,
    })
}

fn validate_condition_operand(
    id: AnimationControllerId,
    resource_path: &Path,
    component_type: &str,
    field_name: &str,
    field_type: ConditionFieldType,
    operator: ComparisonOperator,
    value: &ConditionValue,
) -> Result<Option<&'static str>, AnimationControllerDiagnostic> {
    let valid = match (field_type, value) {
        (ConditionFieldType::Bool, ConditionValue::Bool(_))
        | (ConditionFieldType::String, ConditionValue::String(_)) => {
            matches!(operator, ComparisonOperator::Eq | ComparisonOperator::NotEq)
        }
        (ConditionFieldType::I32, ConditionValue::I32(_))
        | (ConditionFieldType::F32, ConditionValue::F32(_)) => true,
        (
            ConditionFieldType::Enum {
                serialized_variants, ..
            },
            ConditionValue::EnumVariant(variant),
        ) => {
            matches!(operator, ComparisonOperator::Eq | ComparisonOperator::NotEq)
                && serialized_variants.contains(&variant.as_str())
        }
        _ => false,
    };
    if !valid {
        return Err(diagnostic(
            id,
            Some(resource_path.to_path_buf()),
            format!(
                "condition for '{component_type}.{field_name}' has an unsupported operator or value"
            ),
        ));
    }

    Ok(match field_type {
        ConditionFieldType::Enum { enum_type, .. } => Some(enum_type),
        _ => None,
    })
}

fn validate_definition(
    id: AnimationControllerId,
    resource_path: &Path,
    definition: &AnimationController,
) -> Result<(), AnimationControllerDiagnostic> {
    let mut state_ids = HashSet::with_capacity(definition.states.len());
    for state in &definition.states {
        if !state_ids.insert(state.id) {
            return Err(diagnostic(
                id,
                Some(resource_path.to_path_buf()),
                format!("duplicate state id {}", state.id.0),
            ));
        }
    }

    if !state_ids.contains(&definition.entry_state) {
        return Err(diagnostic(
            id,
            Some(resource_path.to_path_buf()),
            format!("entry state {} does not exist", definition.entry_state.0),
        ));
    }

    let mut transition_ids = HashSet::with_capacity(definition.transitions.len());
    for transition in &definition.transitions {
        if !transition_ids.insert(transition.id) {
            return Err(diagnostic(
                id,
                Some(resource_path.to_path_buf()),
                format!("duplicate transition id {}", transition.id.0),
            ));
        }

        if transition.conditions.is_empty() {
            return Err(diagnostic(
                id,
                Some(resource_path.to_path_buf()),
                "transition has no conditions",
            ));
        }

        match transition.source {
            TransitionSource::Any => {
                if transition
                    .conditions
                    .iter()
                    .any(|condition| matches!(condition, TransitionCondition::ClipFinished))
                {
                    return Err(diagnostic(
                        id,
                        Some(resource_path.to_path_buf()),
                        "ClipFinished requires a state-local source",
                    ));
                }
            }
            TransitionSource::State(source) => {
                let Some(state) = definition.states.iter().find(|state| state.id == source) else {
                    return Err(diagnostic(
                        id,
                        Some(resource_path.to_path_buf()),
                        format!("transition source state {} does not exist", source.0),
                    ));
                };
                if transition.target == source && !transition.reenter {
                    return Err(diagnostic(
                        id,
                        Some(resource_path.to_path_buf()),
                        "self-transition must enable re-entry",
                    ));
                }
                if state.playback != ControllerPlayback::Once
                    && transition
                        .conditions
                        .iter()
                        .any(|condition| matches!(condition, TransitionCondition::ClipFinished))
                {
                    return Err(diagnostic(
                        id,
                        Some(resource_path.to_path_buf()),
                        "ClipFinished requires a one-shot source state",
                    ));
                }
            }
        }

        if !state_ids.contains(&transition.target) {
            return Err(diagnostic(
                id,
                Some(resource_path.to_path_buf()),
                format!("transition target state {} does not exist", transition.target.0),
            ));
        }
    }

    Ok(())
}

fn diagnostic(
    controller_id: AnimationControllerId,
    resource_path: Option<PathBuf>,
    message: impl Into<String>,
) -> AnimationControllerDiagnostic {
    AnimationControllerDiagnostic {
        controller_id,
        resource_path,
        message: message.into(),
    }
}
