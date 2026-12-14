use std::collections::HashSet;
use syn::{Attribute, Field, Fields};

#[derive(Default)]
pub struct LuaFieldOptions {
    skipped_fields: HashSet<String>,
}

impl LuaFieldOptions {
    pub fn parse(fields: &Fields) -> syn::Result<Self> {
        let Fields::Named(named) = fields else {
            if fields.iter().any(has_component_field_attribute) {
                return Err(syn::Error::new_spanned(
                    fields,
                    "field-level #[ecs_component(skip_lua)] requires a named struct field",
                ));
            }
            return Ok(Self::default());
        };

        let mut options = Self::default();
        for field in &named.named {
            let Some(ident) = &field.ident else {
                continue;
            };
            for attr in field
                .attrs
                .iter()
                .filter(|attr| attr.path().is_ident("ecs_component"))
            {
                attr.parse_nested_meta(|meta| {
                    if !meta.path.is_ident("skip_lua") {
                        return Err(meta.error("expected field option `skip_lua`"));
                    }
                    if !meta.input.is_empty() {
                        return Err(meta.error("`skip_lua` does not accept a value"));
                    }
                    options.skipped_fields.insert(ident.to_string());
                    Ok(())
                })?;
            }
        }

        Ok(options)
    }

    pub fn skips(&self, field: &Field) -> bool {
        field
            .ident
            .as_ref()
            .is_some_and(|ident| self.skipped_fields.contains(&ident.to_string()))
    }
}

pub fn retained_field_attributes(field: &Field) -> impl Iterator<Item = &Attribute> {
    field
        .attrs
        .iter()
        .filter(|attr| !attr.path().is_ident("ecs_component"))
}

fn has_component_field_attribute(field: &Field) -> bool {
    field
        .attrs
        .iter()
        .any(|attr| attr.path().is_ident("ecs_component"))
}
