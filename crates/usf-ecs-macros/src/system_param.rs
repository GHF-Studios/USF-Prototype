use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{ToTokens, format_ident, quote};
use syn::{
    Data, DeriveInput, Fields, GenericParam, Ident, Member, Type, parse_macro_input, parse_quote,
    punctuated::Punctuated, token::Comma,
};

pub(super) fn derive(input: TokenStream) -> TokenStream {
    let tokens = TokenStream2::from(input.clone());
    let input = parse_macro_input!(input as DeriveInput);
    match expand(tokens, input) {
        Ok(expanded) => expanded.into(),
        Err(error) => error.into_compile_error().into(),
    }
}

fn expand(tokens: TokenStream2, input: DeriveInput) -> syn::Result<TokenStream2> {
    let fields = match &input.data {
        Data::Struct(data) => &data.fields,
        _ => {
            return Err(syn::Error::new_spanned(
                &input.ident,
                "SystemParam requires a struct",
            ));
        }
    };
    if fields.is_empty() {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "SystemParam requires at least one parameter field",
        ));
    }
    let named_fields = matches!(fields, Fields::Named(_));
    let members: Vec<Member> = fields
        .iter()
        .enumerate()
        .map(|(index, field)| {
            field
                .ident
                .clone()
                .map(Member::Named)
                .unwrap_or_else(|| Member::Unnamed(syn::Index::from(index)))
        })
        .collect();
    let locals: Vec<Ident> = (0..fields.iter().count())
        .map(|index| format_ident!("__usf_param_{index}"))
        .collect();
    let field_types: Vec<&Type> = fields.iter().map(|field| &field.ty).collect();
    let field_names: Vec<String> = members
        .iter()
        .map(|member| format!("::{}", member.to_token_stream()))
        .collect();
    let validation_messages: Vec<TokenStream2> = fields
        .iter()
        .map(|field| {
            let mut message = None;
            for attribute in field
                .attrs
                .iter()
                .filter(|attribute| attribute.path().is_ident("system_param"))
            {
                attribute.parse_nested_meta(|meta| {
                    if meta.path.is_ident("validation_message") {
                        message = Some(meta.value()?.parse::<TokenStream2>()?);
                        Ok(())
                    } else {
                        Err(meta.error("unsupported system_param field attribute"))
                    }
                })?;
            }
            Ok(message.unwrap_or_else(|| quote!(err.message)))
        })
        .collect::<syn::Result<_>>()?;

    let name = &input.ident;
    let generics = &input.generics;
    let mut has_builder = false;
    for attribute in input
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("system_param"))
    {
        attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("builder") {
                has_builder = true;
                Ok(())
            } else {
                Err(meta.error("unsupported system_param attribute"))
            }
        })?;
    }
    for lifetime in generics.lifetimes() {
        let ident = &lifetime.lifetime.ident;
        if ident != "w" && ident != "s" {
            return Err(syn::Error::new_spanned(
                lifetime,
                "SystemParam lifetimes must be named `'w` or `'s`",
            ));
        }
    }

    let system_param_generics = generics.clone();
    let mut read_only_generics = generics.clone();
    for field_type in &field_types {
        read_only_generics
            .make_where_clause()
            .predicates
            .push(parse_quote!(#field_type: ::usf_ecs::__private::ReadOnlySystemParam));
    }

    let non_lifetime_params: Vec<&GenericParam> = generics
        .params
        .iter()
        .filter(|parameter| !matches!(parameter, GenericParam::Lifetime(_)))
        .collect();
    let state_generic_declarations = generic_declarations(&non_lifetime_params);
    let state_generic_arguments = generic_arguments(&non_lifetime_params);
    let state_where = where_without_lifetimes(generics)?;
    let (param_impl_generics, param_ty_generics, param_where) =
        system_param_generics.split_for_impl();
    let (read_only_impl_generics, read_only_ty_generics, read_only_where) =
        read_only_generics.split_for_impl();
    let item_arguments: Punctuated<TokenStream2, Comma> = generics
        .params
        .iter()
        .map(|parameter| match parameter {
            GenericParam::Lifetime(parameter) if parameter.lifetime.ident == "w" => {
                quote!('world)
            }
            GenericParam::Lifetime(_) => quote!('state),
            GenericParam::Type(parameter) => {
                let ident = &parameter.ident;
                quote!(#ident)
            }
            GenericParam::Const(parameter) => {
                let ident = &parameter.ident;
                quote!(#ident)
            }
        })
        .collect();

    let field_alias = collision_free_ident("__UsfSystemParamFields", tokens.clone());
    let state_name = collision_free_ident("__UsfSystemParamState", tokens.clone());
    let state_visibility = &input.vis;
    let field_tuple = tuple_type(&field_types);
    let field_pattern = tuple_pattern(&locals);
    let builder_name = collision_free_ident(&format!("{name}Builder"), tokens.clone());
    let builder_types: Vec<Ident> = (0..field_types.len())
        .map(|index| format_ident!("__UsfBuilder{index}"))
        .collect();
    let builder_locals: Vec<Ident> = (0..field_types.len())
        .map(|index| format_ident!("__usf_builder_{index}"))
        .collect();
    let builder_struct = if has_builder {
        if named_fields {
            quote! {
                #[doc(hidden)]
                struct #builder_name<#(#builder_types),*> {
                    #(#members: #builder_types,)*
                }
            }
        } else {
            quote! {
                #[doc(hidden)]
                struct #builder_name<#(#builder_types),*>(#(#builder_types),*);
            }
        }
    } else {
        TokenStream2::new()
    };
    let builder_impl = if has_builder {
        let builder_pattern = if named_fields {
            quote!(#builder_name { #(#members: #builder_locals,)* })
        } else {
            quote!(#builder_name(#(#builder_locals,)*))
        };
        let builder_values = tuple_expression(&builder_locals);
        let mut builder_generics = generics.clone();
        builder_generics.params.extend(
            builder_types
                .iter()
                .map(|ident| GenericParam::Type(parse_quote!(#ident))),
        );
        {
            let where_clause = builder_generics.make_where_clause();
            for (builder, field_type) in builder_types.iter().zip(field_types.iter()) {
                where_clause.predicates.push(parse_quote!(
                    #builder: ::usf_ecs::__private::SystemParamBuilder<#field_type>
                ));
            }
        }
        let (builder_impl_generics, _, builder_where_clause) = builder_generics.split_for_impl();
        let builder_type_generics = quote!(<#(#builder_types),*>);
        quote! {
            unsafe impl #builder_impl_generics
                ::usf_ecs::__private::SystemParamBuilder<#name #param_ty_generics>
                for #builder_name #builder_type_generics #builder_where_clause
            {
                fn build(
                    self,
                    world: &mut ::usf_ecs::__private::BackendWorld,
                ) -> <#name #param_ty_generics as
                    ::usf_ecs::__private::SystemParam>::State
                {
                    let #builder_pattern = self;
                    #state_name {
                        state: ::usf_ecs::__private::SystemParamBuilder::build(
                            #builder_values,
                            world,
                        ),
                    }
                }
            }
        }
    } else {
        TokenStream2::new()
    };
    let struct_value = if named_fields {
        quote!(#name { #(#members: #locals,)* })
    } else {
        quote!(#name(#(#locals,)*))
    };

    // The derive mirrors Bevy's delegated SystemParam contract. Parameter
    // state, access registration, deferred work, validation, and fetch all
    // forward to the declared fields in order.
    Ok(quote! {
        #builder_struct

        const _: () = {
            type #field_alias<'w, 's, #state_generic_declarations> = #field_tuple;

            #[doc(hidden)]
            #state_visibility struct #state_name<#state_generic_declarations> #state_where {
                state: <#field_alias<'static, 'static, #state_generic_arguments> as
                    ::usf_ecs::__private::SystemParam>::State,
            }

            unsafe impl #param_impl_generics
                ::usf_ecs::__private::SystemParam
                for #name #param_ty_generics #param_where
            {
                type State = #state_name<#state_generic_arguments>;
                type Item<'world, 'state> = #name<#item_arguments>;

                fn init_state(world: &mut ::usf_ecs::__private::BackendWorld) -> Self::State {
                    #state_name {
                        state: <#field_alias<'_, '_, #state_generic_arguments> as
                            ::usf_ecs::__private::SystemParam>::init_state(world),
                    }
                }

                fn init_access(
                    state: &Self::State,
                    system_meta: &mut ::usf_ecs::__private::SystemMeta,
                    system_access: &mut ::usf_ecs::__private::SystemAccess,
                    world: &mut ::usf_ecs::__private::BackendWorld,
                ) {
                    <#field_alias<'_, '_, #state_generic_arguments> as
                        ::usf_ecs::__private::SystemParam>::init_access(
                            &state.state, system_meta, system_access, world,
                        );
                }

                fn apply(
                    state: &mut Self::State,
                    system_meta: &::usf_ecs::__private::SystemMeta,
                    world: &mut ::usf_ecs::__private::BackendWorld,
                ) {
                    <#field_alias<'_, '_, #state_generic_arguments> as
                        ::usf_ecs::__private::SystemParam>::apply(
                            &mut state.state, system_meta, world,
                        );
                }

                fn queue(
                    state: &mut Self::State,
                    system_meta: &::usf_ecs::__private::SystemMeta,
                    world: ::usf_ecs::__private::BackendDeferredWorld,
                ) {
                    <#field_alias<'_, '_, #state_generic_arguments> as
                        ::usf_ecs::__private::SystemParam>::queue(
                            &mut state.state, system_meta, world,
                        );
                }

                unsafe fn get_param<'world, 'state>(
                    state: &'state mut Self::State,
                    system_meta: &::usf_ecs::__private::SystemMeta,
                    world: ::usf_ecs::__private::BackendUnsafeWorldCell<'world>,
                    change_tick: ::usf_ecs::__private::BackendTick,
                ) -> ::core::result::Result<
                    Self::Item<'world, 'state>,
                    ::usf_ecs::__private::SystemParamValidationError,
                > {
                    let #field_pattern = &mut state.state;
                    #(
                        let #locals = unsafe {
                            <#field_types as ::usf_ecs::__private::SystemParam>::get_param(
                                #locals, system_meta, world, change_tick,
                            )
                        }.map_err(|err| {
                            ::usf_ecs::__private::SystemParamValidationError::new::<Self>(
                                err.skipped, #validation_messages, #field_names,
                            )
                        })?;
                    )*
                    Ok(#struct_value)
                }
            }

            unsafe impl #read_only_impl_generics
                ::usf_ecs::__private::ReadOnlySystemParam
                for #name #read_only_ty_generics #read_only_where
            {}

            #builder_impl
        };
    })
}

fn generic_declarations(parameters: &[&GenericParam]) -> Punctuated<GenericParam, Comma> {
    parameters
        .iter()
        .map(|parameter| match parameter {
            GenericParam::Type(parameter) => {
                let mut parameter = (*parameter).clone();
                parameter.default = None;
                GenericParam::Type(parameter)
            }
            GenericParam::Const(parameter) => {
                let mut parameter = (*parameter).clone();
                parameter.default = None;
                GenericParam::Const(parameter)
            }
            GenericParam::Lifetime(_) => unreachable!(),
        })
        .collect()
}

fn generic_arguments(parameters: &[&GenericParam]) -> Punctuated<Ident, Comma> {
    parameters
        .iter()
        .map(|parameter| match parameter {
            GenericParam::Type(parameter) => parameter.ident.clone(),
            GenericParam::Const(parameter) => parameter.ident.clone(),
            GenericParam::Lifetime(_) => unreachable!(),
        })
        .collect()
}

fn tuple_type(fields: &[&Type]) -> TokenStream2 {
    let mut fields: Vec<TokenStream2> = fields.iter().map(|field| quote!(#field)).collect();
    while fields.len() > 16 {
        let nested: Vec<_> = fields.drain(..16).collect();
        fields.push(quote!((#(#nested,)*)));
    }
    quote!((#(#fields,)*))
}

fn tuple_pattern(fields: &[Ident]) -> TokenStream2 {
    let mut fields: Vec<TokenStream2> = fields.iter().map(|field| quote!(#field)).collect();
    while fields.len() > 16 {
        let nested: Vec<_> = fields.drain(..16).collect();
        fields.push(quote!((#(#nested,)*)));
    }
    quote!((#(#fields,)*))
}

fn tuple_expression(fields: &[Ident]) -> TokenStream2 {
    let mut fields: Vec<TokenStream2> = fields.iter().map(|field| quote!(#field)).collect();
    while fields.len() > 16 {
        let nested: Vec<_> = fields.drain(..16).collect();
        fields.push(quote!((#(#nested,)*)));
    }
    quote!((#(#fields,)*))
}

fn where_without_lifetimes(generics: &syn::Generics) -> syn::Result<TokenStream2> {
    if generics.where_clause.is_none() {
        return Ok(TokenStream2::new());
    }
    let clause = generics.where_clause.as_ref().unwrap();
    for predicate in &clause.predicates {
        let tokens = predicate.to_token_stream().to_string();
        if tokens.contains("'w") || tokens.contains("'s") {
            return Err(syn::Error::new_spanned(
                predicate,
                "SystemParam where-clauses may not reference 'w or 's",
            ));
        }
    }
    Ok(quote!(#clause))
}

fn collision_free_ident(base: &str, tokens: TokenStream2) -> Ident {
    let source = tokens.to_string();
    for index in 0.. {
        let name = if index == 0 {
            base.to_owned()
        } else {
            format!("{base}_{index}")
        };
        if !source.contains(&name) {
            return Ident::new(&name, Span::call_site());
        }
    }
    unreachable!()
}
