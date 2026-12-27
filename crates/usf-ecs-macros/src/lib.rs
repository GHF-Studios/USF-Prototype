use proc_macro::TokenStream;
use quote::quote;
use syn::{DeriveInput, parse_macro_input};

mod query_data;
mod system_input;
mod system_param;

/// Marks authored Rust data as a component payload accepted by USF queries.
/// The stored ECS component remains a USF-owned carrier.
#[proc_macro_derive(
    Component,
    attributes(component, require, entities, relationship, relationship_target)
)]
pub fn derive_component(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let mut hooks = std::collections::BTreeMap::<String, syn::Path>::new();
    let mut required = Vec::<(syn::Type, Option<syn::Expr>)>::new();
    let mut clone_behavior = quote!(::usf_ecs::PayloadCloneBehavior::Default);
    let mut clone_payload_enabled = false;
    let mut runtime_hooks_enabled = false;
    let mut relationship_target = None::<syn::Type>;
    let mut relationship_source = None::<syn::Type>;
    let mut linked_spawn = false;
    let mut allow_self_referential = false;
    for attribute in input
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("relationship"))
    {
        let result = attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("relationship_target") {
                relationship_target = Some(meta.value()?.parse()?);
                return Ok(());
            }
            if meta.path.is_ident("allow_self_referential") {
                allow_self_referential = true;
                return Ok(());
            }
            Err(meta.error("unsupported relationship option"))
        });
        if let Err(error) = result {
            return error.to_compile_error().into();
        }
    }
    for attribute in input
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("relationship_target"))
    {
        let result = attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("relationship") {
                relationship_source = Some(meta.value()?.parse()?);
                return Ok(());
            }
            if meta.path.is_ident("linked_spawn") {
                linked_spawn = true;
                return Ok(());
            }
            Err(meta.error("unsupported relationship-target option"))
        });
        if let Err(error) = result {
            return error.to_compile_error().into();
        }
    }
    if relationship_target.is_some() && relationship_source.is_some() {
        return syn::Error::new_spanned(
            name,
            "a component cannot be both a relationship source and target",
        )
        .to_compile_error()
        .into();
    }
    for attribute in input
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("component"))
    {
        let result = attribute.parse_nested_meta(|meta| {
            let Some(name) = meta.path.get_ident().map(ToString::to_string) else {
                return Err(meta.error("component hook name must be an identifier"));
            };
            if name == "runtime_hooks" {
                runtime_hooks_enabled = true;
                return Ok(());
            }
            if name == "clone_behavior" {
                let behavior = meta.value()?.parse::<syn::LitStr>()?;
                clone_behavior = match behavior.value().as_str() {
                    "default" => quote!(::usf_ecs::PayloadCloneBehavior::Default),
                    "ignore" => quote!(::usf_ecs::PayloadCloneBehavior::Ignore),
                    "clone" => {
                        clone_payload_enabled = true;
                        quote!(::usf_ecs::PayloadCloneBehavior::Clone)
                    }
                    _ => {
                        return Err(syn::Error::new_spanned(
                            behavior,
                            "expected \"default\", \"ignore\", or \"clone\"",
                        ));
                    }
                };
                return Ok(());
            }
            let path: syn::Path = meta.value()?.parse()?;
            if !matches!(
                name.as_str(),
                "on_add" | "on_insert" | "on_discard" | "on_remove" | "on_despawn"
            ) {
                return Err(meta.error("unsupported component hook"));
            }
            hooks.insert(name, path);
            Ok(())
        });
        if let Err(error) = result {
            return error.to_compile_error().into();
        }
    }
    for attribute in input
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("require"))
    {
        let result = attribute.parse_nested_meta(|meta| {
            let required_type = syn::Type::Path(syn::TypePath {
                qself: None,
                path: meta.path.clone(),
            });
            let constructor = if meta.input.peek(syn::Token![=]) {
                Some(meta.value()?.parse::<syn::Expr>()?)
            } else {
                None
            };
            required.push((required_type, constructor));
            Ok(())
        });
        if let Err(error) = result {
            return error.to_compile_error().into();
        }
    }
    let mut generics = input.generics.clone();
    let type_generics = input.generics.split_for_impl().1;
    generics
        .make_where_clause()
        .predicates
        .push(syn::parse_quote!(#name #type_generics: Send + Sync + 'static));
    if let Some(target) = &relationship_target {
        generics
            .make_where_clause()
            .predicates
            .push(syn::parse_quote!(
                #target: ::usf_ecs::RelationshipTarget
            ));
    }
    let mapped_members: Vec<_> = match &input.data {
        syn::Data::Struct(data) => data
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| {
                field
                    .attrs
                    .iter()
                    .any(|attribute| attribute.path().is_ident("entities"))
            })
            .map(|(index, field)| {
                let ty = &field.ty;
                generics
                    .make_where_clause()
                    .predicates
                    .push(syn::parse_quote!(#ty: ::usf_ecs::MapEntities));
                field
                    .ident
                    .clone()
                    .map(syn::Member::Named)
                    .unwrap_or_else(|| syn::Member::Unnamed(syn::Index::from(index)))
            })
            .collect(),
        _ => Vec::new(),
    };
    let clone_payload = if clone_payload_enabled {
        generics
            .make_where_clause()
            .predicates
            .push(syn::parse_quote!(#name #type_generics: ::core::clone::Clone));
        quote! {
            fn clone_payload(value: &Self) -> Option<Self> {
                Some(value.clone())
            }
        }
    } else {
        quote!()
    };
    let map_entities = mapped_members
        .iter()
        .map(|member| quote!(::usf_ecs::MapEntities::map_entities(&mut self.#member, mapper);));
    let relationship_target_map_entities = if relationship_source.is_some() {
        let member = match &input.data {
            syn::Data::Struct(data) => data
                .fields
                .iter()
                .next()
                .map(|field| {
                    field
                        .ident
                        .clone()
                        .map(syn::Member::Named)
                        .unwrap_or_else(|| syn::Member::Unnamed(syn::Index::from(0)))
                })
                .expect("validated relationship target field"),
            _ => unreachable!(),
        };
        quote!(::usf_ecs::MapEntities::map_entities(&mut self.#member, mapper);)
    } else {
        quote!()
    };
    let source_member = if relationship_target.is_some() {
        let members: Vec<_> = match &input.data {
            syn::Data::Struct(data) => data
                .fields
                .iter()
                .enumerate()
                .filter(|(_, field)| {
                    field
                        .attrs
                        .iter()
                        .any(|attribute| attribute.path().is_ident("entities"))
                })
                .map(|(index, field)| {
                    field
                        .ident
                        .clone()
                        .map(syn::Member::Named)
                        .unwrap_or_else(|| syn::Member::Unnamed(syn::Index::from(index)))
                })
                .collect(),
            _ => Vec::new(),
        };
        let one_field = matches!(&input.data, syn::Data::Struct(data) if data.fields.len() == 1);
        if members.len() != 1 || !one_field {
            return syn::Error::new_spanned(
                name,
                "a relationship source must have one field, marked #[entities]",
            )
            .to_compile_error()
            .into();
        }
        Some(members[0].clone())
    } else {
        None
    };
    if relationship_source.is_some() {
        let valid = matches!(&input.data, syn::Data::Struct(data) if data.fields.len() == 1);
        if !valid {
            return syn::Error::new_spanned(
                name,
                "a relationship target must have exactly one RelationshipSources field",
            )
            .to_compile_error()
            .into();
        }
    }
    for (required_type, constructor) in &required {
        if constructor.is_some() {
            generics.make_where_clause().predicates.push(
                syn::parse_quote!(#required_type: ::usf_ecs::ComponentType + Send + Sync + 'static),
            );
        } else {
            generics.make_where_clause().predicates.push(syn::parse_quote!(
                #required_type: ::usf_ecs::ComponentType + ::core::default::Default + Send + Sync + 'static
            ));
        }
    }
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    let hook_constants = hooks.iter().map(|(hook, path)| {
        let hook = syn::Ident::new(&hook.to_ascii_uppercase(), name.span());
        quote! {
            const #hook: Option<::usf_ecs::ComponentHook> = Some(#path);
        }
    });
    let required_registrations =
        required
            .iter()
            .map(|(required_type, constructor)| match constructor {
                Some(constructor) => quote! {
                builder.register_with::<#required_type, ::usf_ecs::TableStorage>(|| #constructor);
                    },
                None => quote! {
                builder.register::<#required_type, ::usf_ecs::TableStorage>();
                    },
            });
    let (relationship_constants, relationship_impl) = if relationship_target.is_some() {
        let member = source_member.expect("validated relationship source field");
        let target = relationship_target
            .as_ref()
            .expect("validated relationship target type");
        let allow_self = allow_self_referential;
        let from_entity = match &member {
            syn::Member::Named(field) => quote!(Self { #field: entity }),
            syn::Member::Unnamed(_) => quote!(Self(entity)),
        };
        (
            quote! {
                const RELATIONSHIP_ON_INSERT: bool = true;
                const RELATIONSHIP_ON_DISCARD: bool = true;
            },
            quote! {
                impl #impl_generics ::usf_ecs::Relationship for #name #type_generics #where_clause {
                    type Target = #target;
                    const ALLOW_SELF_REFERENTIAL: bool = #allow_self;

                    fn target(&self) -> ::usf_ecs::Entity { self.#member }
                    fn from_target(entity: ::usf_ecs::Entity) -> Self { #from_entity }
                    fn set_target(&mut self, entity: ::usf_ecs::Entity) { self.#member = entity; }
                }
            },
        )
    } else if relationship_source.is_some() {
        let source = relationship_source
            .as_ref()
            .expect("validated relationship source type");
        let linked = linked_spawn;
        let member = match &input.data {
            syn::Data::Struct(data) => data
                .fields
                .iter()
                .next()
                .map(|field| {
                    field
                        .ident
                        .clone()
                        .map(syn::Member::Named)
                        .unwrap_or_else(|| syn::Member::Unnamed(syn::Index::from(0)))
                })
                .expect("validated relationship target field"),
            _ => unreachable!(),
        };
        let from_sources = match &member {
            syn::Member::Named(field) => quote!(Self { #field: sources }),
            syn::Member::Unnamed(_) => quote!(Self(sources)),
        };
        (
            quote! {
                const RELATIONSHIP_ON_DISCARD: bool = true;
                const RELATIONSHIP_ON_DESPAWN: bool = #linked;
            },
            quote! {
                impl #impl_generics ::usf_ecs::RelationshipTarget for #name #type_generics #where_clause {
                    type Source = #source;
                    const LINKED_SPAWN: bool = #linked;

                    fn sources(&self) -> &::usf_ecs::RelationshipSources { &self.#member }
                    fn sources_mut(&mut self) -> &mut ::usf_ecs::RelationshipSources { &mut self.#member }
                    fn from_sources(sources: ::usf_ecs::RelationshipSources) -> Self { #from_sources }
                }
            },
        )
    } else {
        (quote!(), quote!())
    };
    let relationship_hook_dispatch = if relationship_target.is_some() {
        let target = relationship_target
            .as_ref()
            .expect("relationship target type");
        quote! {
            fn run_relationship_hook<__UsfStorage: ::usf_ecs::Storage>(
                kind: ::usf_ecs::ComponentLifecycleKind,
                world: ::usf_ecs::DeferredWorld<'_>,
                context: ::usf_ecs::ComponentHookContext,
            ) {
                match kind {
                    ::usf_ecs::ComponentLifecycleKind::Insert =>
                        ::usf_ecs::__private::source_insert::<Self, #target, __UsfStorage>(world, context),
                    ::usf_ecs::ComponentLifecycleKind::Discard =>
                        ::usf_ecs::__private::source_discard::<Self, #target, __UsfStorage>(world, context),
                    ::usf_ecs::ComponentLifecycleKind::Despawn => {},
                }
            }
        }
    } else if relationship_source.is_some() {
        quote! {
            fn run_relationship_hook<__UsfStorage: ::usf_ecs::Storage>(
                kind: ::usf_ecs::ComponentLifecycleKind,
                world: ::usf_ecs::DeferredWorld<'_>,
                context: ::usf_ecs::ComponentHookContext,
            ) {
                match kind {
                    ::usf_ecs::ComponentLifecycleKind::Discard =>
                        ::usf_ecs::__private::target_discard::<Self, __UsfStorage>(world, context),
                    ::usf_ecs::ComponentLifecycleKind::Despawn =>
                        ::usf_ecs::__private::target_despawn::<Self, __UsfStorage>(world, context),
                    ::usf_ecs::ComponentLifecycleKind::Insert => {},
                }
            }
        }
    } else {
        quote!()
    };
    let expanded = quote! {
        impl #impl_generics ::usf_ecs::ComponentType for #name #type_generics #where_clause {
            const RUNTIME_HOOKS: bool = #runtime_hooks_enabled;
            const CLONE_BEHAVIOR: ::usf_ecs::PayloadCloneBehavior = #clone_behavior;
            #relationship_constants
            #(#hook_constants)*
            #relationship_hook_dispatch
            #clone_payload
            fn map_entities<__UsfMapper: ::usf_ecs::EntityMapper>(
                &mut self,
                mapper: &mut __UsfMapper,
            ) {
                #(#map_entities)*
                #relationship_target_map_entities
            }
            fn register_required_components<__UsfStorage: ::usf_ecs::Storage>(
                builder: &mut ::usf_ecs::RequiredComponentsBuilder<'_, '_, '_>,
            ) {
                #(#required_registrations)*
            }
        }
    };
    quote!(#expanded #relationship_impl).into()
}

/// Bridges a manually implemented USF `FromWorld` contract into the backend
/// hook required by Bevy's `with_input_from` system adapter.
#[proc_macro_derive(FromWorld)]
pub fn derive_from_world(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    quote! {
        impl #impl_generics ::usf_ecs::__private::BackendFromWorldTrait
            for #name #type_generics #where_clause
        {
            fn from_world(
                world: &mut ::usf_ecs::__private::BackendWorld,
            ) -> Self {
                <Self as ::usf_ecs::FromWorld>::from_world(
                    &mut ::usf_ecs::__private::world_mut_from_backend(world),
                )
            }
        }
    }
    .into()
}

/// Recursively remaps every field in an authored entity-bearing data struct.
#[proc_macro_derive(MapEntities)]
pub fn derive_map_entities(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let fields = match &input.data {
        syn::Data::Struct(data) => &data.fields,
        _ => {
            return syn::Error::new_spanned(name, "MapEntities can only be derived for structs")
                .to_compile_error()
                .into();
        }
    };

    let mut generics = input.generics.clone();
    for field in &fields.iter().collect::<Vec<_>>() {
        let ty = &field.ty;
        generics
            .make_where_clause()
            .predicates
            .push(syn::parse_quote!(#ty: ::usf_ecs::MapEntities));
    }
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    let members = fields.iter().enumerate().map(|(index, field)| {
        field
            .ident
            .clone()
            .map(syn::Member::Named)
            .unwrap_or_else(|| syn::Member::Unnamed(syn::Index::from(index)))
    });
    let expanded = quote! {
        impl #impl_generics ::usf_ecs::MapEntities for #name #type_generics #where_clause {
            fn map_entities<__UsfMapper: ::usf_ecs::EntityMapper>(
                &mut self,
                mapper: &mut __UsfMapper,
            ) {
                #( ::usf_ecs::MapEntities::map_entities(&mut self.#members, mapper); )*
            }
        }
    };
    expanded.into()
}

/// Composes fields of a Rust struct as an ECS component bundle.
#[proc_macro_derive(Bundle)]
pub fn derive_bundle(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let fields = match &input.data {
        syn::Data::Struct(data) => &data.fields,
        _ => {
            return syn::Error::new_spanned(name, "Bundle can only be derived for structs")
                .to_compile_error()
                .into();
        }
    };
    let (accessors, field_types): (Vec<_>, Vec<_>) = fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            let accessor = field
                .ident
                .as_ref()
                .map(|ident| quote!(#ident))
                .unwrap_or_else(|| {
                    let index = syn::Index::from(index);
                    quote!(#index)
                });
            (accessor, field.ty.clone())
        })
        .unzip();
    let mut generics = input.generics.clone();
    for ty in &field_types {
        generics
            .make_where_clause()
            .predicates
            .push(syn::parse_quote!(#ty: ::usf_ecs::ComponentType + Send + Sync + 'static));
    }
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    let values = accessors
        .iter()
        .map(|field| quote!(::usf_ecs::Component::new(self.#field)));
    let bundle = quote!((#(#values,)*));
    let batch_values = accessors
        .iter()
        .map(|field| quote!(::usf_ecs::Component::new(value.#field)));
    let batch_bundle = quote!((#(#batch_values,)*));
    let tuple_types = field_types
        .iter()
        .map(|ty| quote!(::usf_ecs::Component<#ty>));
    let tuple_type = quote!((#(#tuple_types,)*));
    let expanded = quote! {
        impl #impl_generics ::usf_ecs::Bundle for #name #type_generics #where_clause {
            type Backend = #tuple_type;
            fn into_backend(self) -> Self::Backend {
                #bundle
            }
            fn spawn_many_into<I>(bundles: I, world: &mut ::usf_ecs::WorldMut<'_>) -> ::std::vec::Vec<::usf_ecs::Entity>
            where I: ::std::iter::IntoIterator<Item = Self> {
                <#tuple_type as ::usf_ecs::Bundle>::spawn_many_into(
                    bundles.into_iter().map(|value| #batch_bundle),
                    world,
                )
            }
            fn spawn_into(self, world: &mut ::usf_ecs::WorldMut<'_>) -> ::usf_ecs::Entity {
                world.spawn(#bundle).id()
            }
            fn insert_into(self, world: &mut ::usf_ecs::WorldMut<'_>, entity: ::usf_ecs::Entity) -> bool {
                world.insert(entity, #bundle)
            }
            fn command_spawn(self, commands: &mut ::usf_ecs::Commands<'_, '_>) -> ::usf_ecs::Entity {
                commands.spawn(#bundle).id()
            }
            fn command_insert(self, commands: &mut ::usf_ecs::Commands<'_, '_>, entity: ::usf_ecs::Entity) {
                commands.insert(entity, #bundle);
            }
            fn command_try_insert_if_new(self, commands: &mut ::usf_ecs::Commands<'_, '_>, entity: ::usf_ecs::Entity) {
                <#tuple_type as ::usf_ecs::Bundle>::command_try_insert_if_new(#bundle, commands, entity);
            }
        }
    };
    expanded.into()
}

/// Defines a system-set label using the USF-facing namespace.
#[proc_macro_derive(SystemSet)]
pub fn derive_system_set(input: TokenStream) -> TokenStream {
    derive_label(input, "SystemSet")
}

/// Defines a schedule label using the USF-facing namespace.
#[proc_macro_derive(ScheduleLabel)]
pub fn derive_schedule_label(input: TokenStream) -> TokenStream {
    derive_label(input, "ScheduleLabel")
}

/// Defines a typed application/sub-application label using the USF namespace.
#[proc_macro_derive(AppLabel)]
pub fn derive_app_label(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    if !matches!(input.data, syn::Data::Struct(ref data) if matches!(data.fields, syn::Fields::Unit))
        || !input.generics.params.is_empty()
    {
        return syn::Error::new_spanned(
            input,
            "AppLabel can only be derived for a non-generic unit struct",
        )
        .to_compile_error()
        .into();
    }

    let name = &input.ident;
    quote! {
        impl ::usf_app::AppLabel for #name {
            fn app_label_key(&self) -> ::std::string::String {
                ::std::format!("type:{}", ::core::any::type_name::<Self>())
            }
        }
    }
    .into()
}

/// Implements a custom system parameter using the USF-facing parameter fields.
///
/// The generated backend implementation points through `usf_ecs`'s hidden
/// support path, so authored crates do not need a direct `bevy_ecs` dependency.
#[proc_macro_derive(SystemParam, attributes(system_param))]
pub fn derive_system_param(input: TokenStream) -> TokenStream {
    system_param::derive(input)
}

/// Implements the USF and substrate contracts for a one-field input wrapper.
#[proc_macro_derive(SystemInput)]
pub fn derive_system_input(input: TokenStream) -> TokenStream {
    system_input::derive(input)
}

/// Bridges a USF-authored input conversion into the substrate system contract.
#[proc_macro_derive(FromInput, attributes(from_input))]
pub fn derive_from_input(input: TokenStream) -> TokenStream {
    system_input::derive_from_input(input)
}

/// Composes supported USF query fields into a named query-data shape.
#[proc_macro_derive(QueryData, attributes(query_data))]
pub fn derive_query_data(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    query_data::derive(input).into()
}

fn derive_label(input: TokenStream, usf_trait: &str) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let generics = &input.generics;
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    let usf_trait = syn::Ident::new(usf_trait, name.span());
    let expanded = quote! {
        impl #impl_generics ::usf_ecs::#usf_trait for #name #type_generics #where_clause {}
    };
    expanded.into()
}
