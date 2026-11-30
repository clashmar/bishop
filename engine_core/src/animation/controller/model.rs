use crate::animation::ClipId;
use std::path::PathBuf;

/// Identifies a registered animation controller asset.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Deserialize,
    serde::Serialize,
)]
pub struct AnimationControllerId(
    /// Numeric registry identifier.
    pub usize,
);

/// Identifies a controller state independently of its display name.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Deserialize, serde::Serialize,
)]
pub struct AnimationStateId(
    /// Stable numeric state identifier.
    pub u32,
);

/// Identifies a logical clip slot used by a controller state.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Deserialize, serde::Serialize)]
pub struct AnimationClipSlotId(
    /// Authored logical slot name.
    pub String,
);

/// Defines states and ordered transitions for an animation controller.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct AnimationController {
    /// State entered when the controller starts.
    pub entry_state: AnimationStateId,
    /// States available to this controller.
    pub states: Vec<AnimationState>,
    /// Ordered transitions evaluated by the controller.
    pub transitions: Vec<AnimationTransition>,
}

/// Defines one named controller state and its clip playback policy.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct AnimationState {
    /// Stable identifier used by transitions.
    pub id: AnimationStateId,
    /// Author-facing display name.
    pub name: String,
    /// Logical clip slot bound by each controlled entity.
    pub clip_slot: AnimationClipSlotId,
    /// Playback policy used while this state is active.
    pub playback: ControllerPlayback,
}

/// Defines a condition-gated edge from any state or one specific state.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct AnimationTransition {
    /// States from which this transition may be considered.
    pub source: TransitionSource,
    /// State entered when all conditions pass.
    pub target: AnimationStateId,
    /// Conditions combined to determine transition eligibility.
    pub conditions: Vec<TransitionCondition>,
    /// Whether a transition may re-enter its current state.
    pub reenter: bool,
}

/// Selects the states from which a transition may be evaluated.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum TransitionSource {
    /// Allows this edge to be evaluated from any active state.
    Any,
    /// Allows this edge only from the identified active state.
    State(AnimationStateId),
}

/// Describes a condition that must be satisfied before a transition.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub enum TransitionCondition {
    /// Compares one reflected component field to an authored value.
    ComponentField {
        /// Registered component type name.
        component_type: String,
        /// Reflected field name.
        field_name: String,
        /// Comparison applied to the field value.
        operator: ComparisonOperator,
        /// Authored value compared with the field.
        value: ConditionValue,
    },
    /// Passes when the source state's one-shot clip has finished.
    ClipFinished,
}

/// Compares a reflected component field with an authored value.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum ComparisonOperator {
    /// Tests equality.
    Eq,
    /// Tests inequality.
    NotEq,
    /// Tests whether the field is less than the expected value.
    Less,
    /// Tests whether the field is less than or equal to the expected value.
    LessOrEqual,
    /// Tests whether the field is greater than the expected value.
    Greater,
    /// Tests whether the field is greater than or equal to the expected value.
    GreaterOrEqual,
}

/// Stores an authored value for a reflected field condition.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum ConditionValue {
    /// Boolean field value.
    Bool(bool),
    /// Signed integer field value.
    I32(i32),
    /// Floating-point field value.
    F32(f32),
    /// String field value.
    String(String),
    /// Serialized name of a unit-enum variant.
    EnumVariant(String),
}

/// Binds one controller clip slot to an entity's animation clip.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct AnimationClipBinding {
    /// Logical controller slot being bound.
    pub slot: AnimationClipSlotId,
    /// Entity-local animation clip used for the slot.
    pub clip: ClipId,
}

/// Defines whether a controller state loops or plays once.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum ControllerPlayback {
    /// Repeats the bound clip.
    Loop,
    /// Plays the bound clip once.
    Once,
}

/// Describes a controller load or runtime validation failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnimationControllerDiagnostic {
    /// Controller asset associated with the diagnostic.
    pub controller_id: AnimationControllerId,
    /// Registered resource path, when available.
    pub resource_path: Option<PathBuf>,
    /// Human-readable diagnostic message.
    pub message: String,
}

/// Tracks the currently active controller state for one animation instance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnimationControllerRuntime {
    /// Controller asset driving this instance.
    pub controller_id: AnimationControllerId,
    /// Active state identifier.
    pub state: AnimationStateId,
    /// Playback policy active for the current state.
    pub playback: ControllerPlayback,
}
