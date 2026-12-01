use crate::animation::controller::{
    AnimationController, AnimationControllerDiagnostic, AnimationControllerId, ControllerPlayback,
    TransitionCondition, TransitionSource,
};
use crate::animation::clips::ClipDef;
use crate::animation::ClipId;
use crate::assets::{AssetKey, AssetRegistry};
use crate::storage::ResourceSource;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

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
    resource_path: PathBuf,
    controller_id: AnimationControllerId,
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

        Ok(CompiledController {
            definition,
            resource_path,
            controller_id: id,
        })
    }
}

impl CompiledController {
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

fn validate_definition(
    id: AnimationControllerId,
    resource_path: &PathBuf,
    definition: &AnimationController,
) -> Result<(), AnimationControllerDiagnostic> {
    let mut state_ids = HashSet::with_capacity(definition.states.len());
    for state in &definition.states {
        if !state_ids.insert(state.id) {
            return Err(diagnostic(
                id,
                Some(resource_path.clone()),
                format!("duplicate state id {}", state.id.0),
            ));
        }
    }

    if !state_ids.contains(&definition.entry_state) {
        return Err(diagnostic(
            id,
            Some(resource_path.clone()),
            format!("entry state {} does not exist", definition.entry_state.0),
        ));
    }

    for transition in &definition.transitions {
        if transition.conditions.is_empty() {
            return Err(diagnostic(
                id,
                Some(resource_path.clone()),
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
                        Some(resource_path.clone()),
                        "ClipFinished requires a state-local source",
                    ));
                }
            }
            TransitionSource::State(source) => {
                let Some(state) = definition.states.iter().find(|state| state.id == source) else {
                    return Err(diagnostic(
                        id,
                        Some(resource_path.clone()),
                        format!("transition source state {} does not exist", source.0),
                    ));
                };
                if transition.target == source && !transition.reenter {
                    return Err(diagnostic(
                        id,
                        Some(resource_path.clone()),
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
                        Some(resource_path.clone()),
                        "ClipFinished requires a one-shot source state",
                    ));
                }
            }
        }

        if !state_ids.contains(&transition.target) {
            return Err(diagnostic(
                id,
                Some(resource_path.clone()),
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
