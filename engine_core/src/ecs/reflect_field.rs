use crate::ecs::{Pivot, SpriteId};
use bishop::types::{Vec2, Vec3};
use std::borrow::Cow;

/// Supported condition operand types.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConditionFieldType {
    /// Boolean equality operand.
    Bool,
    /// Signed integer comparison operand.
    I32,
    /// Floating-point comparison operand.
    F32,
    /// String equality operand.
    String,
    /// Unit enum represented by canonical Serde variant names.
    Enum {
        /// Rust type name used to identify the enum.
        enum_type: &'static str,
        /// Supported serialized variant names.
        serialized_variants: &'static [&'static str],
    },
}

/// A reflected component field's condition value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ConditionFieldValue<'a> {
    /// Boolean value.
    Bool(bool),
    /// Signed integer value.
    I32(i32),
    /// Floating-point value.
    F32(f32),
    /// Borrowed string value.
    String(&'a str),
    /// Unit enum value represented by its canonical Serde name.
    Enum {
        /// Rust type name used to identify the enum.
        enum_type: &'static str,
        /// Canonical serialized name of the active variant.
        serialized_variant: &'static str,
    },
}

/// Static descriptor for a supported condition field.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConditionFieldDescriptor {
    /// Reflected field name.
    pub name: &'static str,
    /// Supported condition operand type.
    pub value_type: ConditionFieldType,
}

/// Reflection for unit enums whose Serde representation is a string.
pub trait ReflectEnum {
    /// Returns the current Serde variant name when this is a supported unit variant.
    fn serialized_variant(&self) -> Option<&'static str>;

    /// Returns the Rust type name used to identify this enum in condition references.
    fn enum_type_name() -> &'static str
    where
        Self: Sized;

    /// Returns the canonical Serde variant names for this enum.
    fn serialized_variants() -> &'static [&'static str]
    where
        Self: Sized;
}

/// One mutable field value.
pub enum FieldValue<'a> {
    Text(&'a mut String),
    Float(&'a mut f32),
    Int(&'a mut i32),
    Bool(&'a mut bool),
    Vec2(&'a mut Vec2),
    Vec3(&'a mut Vec3),
    SpriteId(&'a mut SpriteId),
    Pivot(&'a mut Pivot),
    /// Read-only unit enum value.
    Enum(&'a mut dyn ReflectEnum),
}

/// Metadata that the inspector consumes.
pub struct FieldInfo<'a> {
    pub name: &'static str,
    pub value: FieldValue<'a>,
    pub widget_hint: Option<&'static str>,
}

/// Trait that every component needs to expose.
pub trait Reflect {
    /// Returns a vector of mutable descriptors for all fields.
    fn fields(&mut self) -> Vec<FieldInfo<'_>>;

    /// Reads one supported condition field without mutating or cloning the component.
    fn condition_field(&self, _name: &str) -> Option<ConditionFieldValue<'_>> {
        None
    }

    /// Returns static descriptors for the component's supported condition fields.
    fn condition_fields() -> &'static [ConditionFieldDescriptor]
    where
        Self: Sized,
    {
        &[]
    }
}

/// Helper trait
pub trait ReflectField {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a>;

    /// Returns a supported condition value without cloning the field.
    fn condition_value(&self) -> Option<ConditionFieldValue<'_>> {
        None
    }

    /// Returns the field's supported condition type, if any.
    fn condition_type() -> Option<ConditionFieldType>
    where
        Self: Sized,
    {
        None
    }
}

/// Helper that attaches a hint to a `FieldInfo`.
impl<'a> FieldInfo<'a> {
    /// Consumes `self` and returns a new `FieldInfo` with the supplied hint.
    pub fn with_hint(mut self, hint: Option<&'static str>) -> Self {
        self.widget_hint = hint;
        self
    }
}

impl<T: ReflectEnum> ReflectField for T {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::Enum(field),
            widget_hint: None,
        }
    }

    fn condition_value(&self) -> Option<ConditionFieldValue<'_>> {
        self.serialized_variant()
            .map(|serialized_variant| ConditionFieldValue::Enum {
                enum_type: T::enum_type_name(),
                serialized_variant,
            })
    }

    fn condition_type() -> Option<ConditionFieldType> {
        Some(ConditionFieldType::Enum {
            enum_type: T::enum_type_name(),
            serialized_variants: T::serialized_variants(),
        })
    }
}

impl ReflectField for String {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::Text(field),
            widget_hint: None,
        }
    }

    fn condition_value(&self) -> Option<ConditionFieldValue<'_>> {
        Some(ConditionFieldValue::String(self))
    }

    fn condition_type() -> Option<ConditionFieldType> {
        Some(ConditionFieldType::String)
    }
}

impl ReflectField for f32 {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::Float(field),
            widget_hint: None,
        }
    }

    fn condition_value(&self) -> Option<ConditionFieldValue<'_>> {
        Some(ConditionFieldValue::F32(*self))
    }

    fn condition_type() -> Option<ConditionFieldType> {
        Some(ConditionFieldType::F32)
    }
}

impl ReflectField for i32 {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::Int(field),
            widget_hint: None,
        }
    }

    fn condition_value(&self) -> Option<ConditionFieldValue<'_>> {
        Some(ConditionFieldValue::I32(*self))
    }

    fn condition_type() -> Option<ConditionFieldType> {
        Some(ConditionFieldType::I32)
    }
}

impl ReflectField for bool {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::Bool(field),
            widget_hint: None,
        }
    }

    fn condition_value(&self) -> Option<ConditionFieldValue<'_>> {
        Some(ConditionFieldValue::Bool(*self))
    }

    fn condition_type() -> Option<ConditionFieldType> {
        Some(ConditionFieldType::Bool)
    }
}

impl ReflectField for Vec2 {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::Vec2(field),
            widget_hint: None,
        }
    }
}

impl ReflectField for Vec3 {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::Vec3(field),
            widget_hint: None,
        }
    }
}

impl ReflectField for SpriteId {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::SpriteId(field),
            widget_hint: None,
        }
    }
}

impl ReflectField for Pivot {
    fn field_info<'a>(field: &'a mut Self, name: &'static str) -> FieldInfo<'a> {
        FieldInfo {
            name,
            value: FieldValue::Pivot(field),
            widget_hint: None,
        }
    }
}

pub fn parse_field_name(name: &str) -> Cow<'_, str> {
    // Fast path
    if !name.contains('_')
        && name
            .chars()
            .next()
            .map(|c| c.is_ascii_uppercase())
            .unwrap_or(false)
    {
        return Cow::Borrowed(name);
    }

    // Split on '_' and capitalise each segment
    let mut parts = name.split('_').filter(|s| !s.is_empty());

    // Build the first part (to avoid an extra allocation when possible)
    let first = match parts.next() {
        Some(p) => {
            let mut chars = p.chars();
            let first_char = chars.next().map(|c| c.to_ascii_uppercase());
            let rest: String = chars.collect();
            match first_char {
                Some(f) => format!("{}{}", f, rest),
                None => String::new(),
            }
        }
        None => return Cow::Borrowed(name), // empty input
    };

    // Append the remaining parts, each preceded by a space
    let result = parts.fold(first, |mut acc, part| {
        let mut chars = part.chars();
        let first_char = chars.next().map(|c| c.to_ascii_uppercase());
        let rest: String = chars.collect();
        if let Some(f) = first_char {
            acc.push(' ');
            acc.push_str(&format!("{}{}", f, rest));
        }
        acc
    });

    Cow::Owned(result)
}
