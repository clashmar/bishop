extern crate proc_macro;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::Attribute;
use syn::Data;
use syn::DeriveInput;
use syn::Fields;
use syn::Ident;
use syn::LitStr;
use syn::Token;
use syn::parse_macro_input;

/// `#[derive(Reflect)]` generates mutable inspector fields and shared condition reads.
#[proc_macro_derive(Reflect, attributes(widget))]
pub fn derive_reflect(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = input.ident;
    let generics = input.generics;

    let (field_infos, condition_matches, condition_descriptors) = match input.data {
        Data::Struct(data) => match reflect_struct_fields(&name, &data.fields) {
            Ok(generated) => generated,
            Err(error) => return error.to_compile_error().into(),
        },
        _ => {
            return syn::Error::new_spanned(name, "Reflect can only be derived for structs")
                .to_compile_error()
                .into();
        }
    };

    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let expanded = quote! {
        impl #impl_generics crate::ecs::reflect_field::Reflect for #name #ty_generics #where_clause {
            fn fields(&mut self) -> ::std::vec::Vec<crate::ecs::reflect_field::FieldInfo<'_>> {
                ::std::vec![#(#field_infos),*]
            }

            fn condition_field(
                &self,
                name: &str,
            ) -> Option<crate::ecs::reflect_field::ConditionFieldValue<'_>> {
                match name {
                    #(#condition_matches),*
                    _ => None,
                }
            }

            fn condition_fields() -> &'static [crate::ecs::reflect_field::ConditionFieldDescriptor] {
                static FIELDS: ::std::sync::OnceLock<
                    ::std::vec::Vec<crate::ecs::reflect_field::ConditionFieldDescriptor>
                > = ::std::sync::OnceLock::new();

                FIELDS.get_or_init(|| {
                    let mut fields = ::std::vec::Vec::new();
                    #(#condition_descriptors)*
                    fields
                })
            }
        }
    };

    TokenStream::from(expanded)
}

/// `#[derive(ReflectEnum)]` exposes canonical Serde names for unit variants.
#[proc_macro_derive(ReflectEnum, attributes(serde))]
pub fn derive_reflect_enum(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = input.ident;
    let generics = input.generics;

    let Data::Enum(data) = input.data else {
        return syn::Error::new_spanned(name, "ReflectEnum can only be derived for enums")
            .to_compile_error()
            .into();
    };

    if has_serde_representation_override(&input.attrs) {
        return syn::Error::new_spanned(
            name,
            "ReflectEnum does not support tagged or untagged Serde enum representations",
        )
        .to_compile_error()
        .into();
    }

    let rename_all = match serde_string_attribute(&input.attrs, "rename_all") {
        Ok(rename) => rename,
        Err(error) => return error.to_compile_error().into(),
    };

    let mut variants: Vec<(Ident, Option<String>)> = Vec::with_capacity(data.variants.len());
    for variant in data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return syn::Error::new_spanned(
                variant,
                "ReflectEnum only supports unit variants",
            )
            .to_compile_error()
            .into();
        }

        let ident = variant.ident;
        if has_serde_skip(&variant.attrs) {
            variants.push((ident, None));
            continue;
        }
        let default_name = match &rename_all {
            Some(rule) => match apply_rename_rule(&ident.to_string(), rule) {
                Some(name) => name,
                None => {
                    return syn::Error::new_spanned(
                        ident,
                        format!("unsupported Serde rename_all rule `{rule}`"),
                    )
                    .to_compile_error()
                    .into();
                }
            },
            None => ident.to_string(),
        };
        let serialized_name = match serde_string_attribute(&variant.attrs, "rename") {
            Ok(Some(name)) => name,
            Ok(None) => default_name,
            Err(error) => return error.to_compile_error().into(),
        };
        variants.push((ident, Some(serialized_name)));
    }

    let arms = variants.iter().map(|(ident, value)| match value {
        Some(value) => quote! { Self::#ident => Some(#value) },
        None => quote! { Self::#ident => None },
    });
    let values = variants.iter().filter_map(|(_, value)| value.as_ref());
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    let expanded = quote! {
        impl #impl_generics crate::ecs::reflect_field::ReflectEnum for #name #ty_generics #where_clause {
            fn serialized_variant(&self) -> Option<&'static str> {
                match self {
                    #(#arms),*
                }
            }

            fn enum_type_name() -> &'static str {
                ::std::any::type_name::<Self>()
            }

            fn serialized_variants() -> &'static [&'static str] {
                &[#(#values),*]
            }
        }
    };

    TokenStream::from(expanded)
}

fn reflect_struct_fields(
    name: &Ident,
    fields: &Fields,
) -> syn::Result<(Vec<TokenStream2>, Vec<TokenStream2>, Vec<TokenStream2>)> {
    let mut field_infos = Vec::new();
    let mut condition_matches = Vec::new();
    let mut condition_descriptors = Vec::new();

    match fields {
        Fields::Named(named) => {
            for field in &named.named {
                let field_name = field.ident.as_ref().unwrap();
                let field_string = field_name.to_string();
                add_field_tokens(
                    &mut field_infos,
                    &mut condition_matches,
                    &mut condition_descriptors,
                    &field.ty,
                    quote! { self.#field_name },
                    &field_string,
                    &field.attrs,
                );
            }
        }
        Fields::Unnamed(unnamed) => {
            for (index, field) in unnamed.unnamed.iter().enumerate() {
                let field_name = if unnamed.unnamed.len() == 1 {
                    name.to_string()
                } else {
                    format!("field_{index}")
                };
                let index = syn::Index::from(index);
                add_field_tokens(
                    &mut field_infos,
                    &mut condition_matches,
                    &mut condition_descriptors,
                    &field.ty,
                    quote! { self.#index },
                    &field_name,
                    &field.attrs,
                );
            }
        }
        Fields::Unit => {}
    }

    Ok((field_infos, condition_matches, condition_descriptors))
}

fn add_field_tokens(
    field_infos: &mut Vec<TokenStream2>,
    condition_matches: &mut Vec<TokenStream2>,
    condition_descriptors: &mut Vec<TokenStream2>,
    ty: &syn::Type,
    access: TokenStream2,
    field_name: &str,
    attrs: &[Attribute],
) {
    let hint_expr = match widget_hint(attrs) {
        Some(hint) => quote! { Some(#hint) },
        None => quote! { None },
    };
    let field_name_lit = field_name;

    field_infos.push(quote! {
        <#ty as crate::ecs::reflect_field::ReflectField>::field_info(
            &mut #access,
            #field_name_lit
        )
        .with_hint(#hint_expr)
    });
    condition_matches.push(quote! {
        #field_name_lit => {
            <#ty as crate::ecs::reflect_field::ReflectField>::condition_value(&#access)
        }
    });
    condition_descriptors.push(quote! {
        if let Some(value_type) =
            <#ty as crate::ecs::reflect_field::ReflectField>::condition_type()
        {
            fields.push(crate::ecs::reflect_field::ConditionFieldDescriptor {
                name: #field_name_lit,
                value_type,
            });
        }
    });
}

fn widget_hint(attrs: &[Attribute]) -> Option<String> {
    for attr in attrs {
        if !attr.path().is_ident("widget") {
            continue;
        }

        let parser = |input: syn::parse::ParseStream| {
            if input.peek(Token![=]) {
                let _eq: Token![=] = input.parse()?;
            }
            let lit: LitStr = input.parse()?;
            Ok(lit)
        };

        if let Ok(lit) = attr.parse_args_with(parser) {
            return Some(lit.value());
        }
    }
    None
}

fn serde_string_attribute(attrs: &[Attribute], key: &str) -> syn::Result<Option<String>> {
    for attr in attrs {
        if !attr.path().is_ident("serde") {
            continue;
        }

        let mut value = None;
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident(key) {
                if meta.input.peek(Token![=]) {
                    let literal: LitStr = meta.value()?.parse()?;
                    value = Some(literal.value());
                } else {
                    meta.parse_nested_meta(|nested| {
                        if nested.path.is_ident("serialize") {
                            let literal: LitStr = nested.value()?.parse()?;
                            value = Some(literal.value());
                        } else if nested.path.is_ident("deserialize") {
                            let _: LitStr = nested.value()?.parse()?;
                        }
                        Ok(())
                    })?;
                }
            }
            Ok(())
        })?;
        if value.is_some() {
            return Ok(value);
        }
    }
    Ok(None)
}

fn has_serde_skip(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("serde"))
        .any(|attr| {
            let mut found = false;
            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("skip") || meta.path.is_ident("skip_serializing") {
                    found = true;
                }
                Ok(())
            });
            found
        })
}

fn has_serde_representation_override(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("serde"))
        .any(|attr| {
            let mut found = false;
            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("tag")
                    || meta.path.is_ident("content")
                    || meta.path.is_ident("untagged")
                {
                    found = true;
                }
                Ok(())
            });
            found
        })
}

fn apply_rename_rule(name: &str, rule: &str) -> Option<String> {
    let snake = to_snake_case(name);
    match rule {
        "lowercase" => Some(name.to_ascii_lowercase()),
        "UPPERCASE" => Some(name.to_ascii_uppercase()),
        "PascalCase" => Some(name.to_owned()),
        "camelCase" => {
            let mut chars = name.chars();
            let first = chars.next()?.to_ascii_lowercase();
            Some(format!("{first}{}", chars.collect::<String>()))
        }
        "snake_case" => Some(snake),
        "SCREAMING_SNAKE_CASE" => Some(snake.to_ascii_uppercase()),
        "kebab-case" => Some(snake.replace('_', "-")),
        "SCREAMING-KEBAB-CASE" => Some(snake.replace('_', "-").to_ascii_uppercase()),
        _ => None,
    }
}

fn to_snake_case(name: &str) -> String {
    let mut result = String::with_capacity(name.len());
    let chars: Vec<char> = name.chars().collect();

    for (index, character) in chars.iter().copied().enumerate() {
        if character.is_ascii_uppercase() {
            let previous_is_lower_or_digit = index > 0
                && (chars[index - 1].is_ascii_lowercase() || chars[index - 1].is_ascii_digit());
            let next_is_lowercase = chars
                .get(index + 1)
                .is_some_and(|next| next.is_ascii_lowercase());
            let previous_is_uppercase = index > 0 && chars[index - 1].is_ascii_uppercase();
            if previous_is_lower_or_digit || (previous_is_uppercase && next_is_lowercase) {
                result.push('_');
            }
            result.push(character.to_ascii_lowercase());
        } else {
            result.push(character);
        }
    }

    result
}
