use proc_macro2::TokenStream;
use quote::quote;

pub(crate) fn callbacks(
    component: &syn::Ident,
    condition_reflection: bool,
) -> (TokenStream, TokenStream) {
    if !condition_reflection {
        return (quote! { None }, quote! { None });
    }

    (
        quote! {
            Some(|ecs: &crate::ecs::ecs::Ecs,
                  entity: crate::ecs::entity::Entity,
                  field_name: &str| {
                ecs.get::<#component>(entity).and_then(|component| {
                    <#component as crate::ecs::reflect_field::Reflect>::condition_field(
                        component,
                        field_name,
                    )
                })
            })
        },
        quote! {
            Some(<#component as crate::ecs::reflect_field::Reflect>::condition_fields)
        },
    )
}
