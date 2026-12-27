use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Data, DeriveInput, Fields, parse_macro_input};

pub(super) fn derive(input: TokenStream) -> TokenStream {
    let tokens = TokenStream2::from(input.clone());
    let input = parse_macro_input!(input as DeriveInput);
    match expand(tokens, input) {
        Ok(expanded) => expanded.into(),
        Err(error) => error.into_compile_error().into(),
    }
}

pub(super) fn derive_from_input(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand_from_input(input) {
        Ok(expanded) => expanded.into(),
        Err(error) => error.into_compile_error().into(),
    }
}

fn expand_from_input(input: DeriveInput) -> syn::Result<TokenStream2> {
    let source = input
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("from_input"))
        .map(|attribute| attribute.parse_args::<syn::Type>())
        .collect::<syn::Result<Vec<_>>>()?;
    let [source] = source.as_slice() else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "FromInput derive requires exactly one #[from_input(SourceInput)] attribute",
        ));
    };

    let name = &input.ident;
    let mut generics = input.generics.clone();
    let (_, type_generics, _) = input.generics.split_for_impl();
    generics
        .make_where_clause()
        .predicates
        .push(syn::parse_quote!(
            #name #type_generics: ::usf_ecs::FromInput<#source>
        ));
    generics
        .make_where_clause()
        .predicates
        .push(syn::parse_quote!(
            #source: ::usf_ecs::__private::SystemInput
        ));
    generics
        .make_where_clause()
        .predicates
        .push(syn::parse_quote!(
            #name #type_generics: ::usf_ecs::__private::SystemInput
        ));
    generics
        .make_where_clause()
        .predicates
        .push(syn::parse_quote!(
            for<'__usf_i> #source: ::usf_ecs::__private::SystemInput<
                Inner<'__usf_i> = <#source as ::usf_ecs::SystemInput>::Inner<'__usf_i>
            >
        ));
    generics
        .make_where_clause()
        .predicates
        .push(syn::parse_quote!(
            for<'__usf_i> #name #type_generics: ::usf_ecs::__private::SystemInput<
                Inner<'__usf_i> = <#name #type_generics as ::usf_ecs::SystemInput>::Inner<'__usf_i>
            >
        ));
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();

    Ok(quote! {
        impl #impl_generics ::usf_ecs::__private::FromInput<#source>
            for #name #type_generics #where_clause
        {
            fn from_inner<'i>(
                inner: <#source as ::usf_ecs::__private::SystemInput>::Inner<'i>,
            ) -> <Self as ::usf_ecs::__private::SystemInput>::Inner<'i> {
                <Self as ::usf_ecs::FromInput<#source>>::from_inner(inner)
            }
        }
    })
}

fn expand(_tokens: TokenStream2, input: DeriveInput) -> syn::Result<TokenStream2> {
    let input_ident = &input.ident;
    if input.generics.lifetimes().next().is_some() {
        return Err(syn::Error::new_spanned(
            &input.generics,
            "SystemInput derive does not support input types with lifetime parameters; use InRef or InMut for borrowed inputs",
        ));
    }

    let (field_type, construct) = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                (&fields.unnamed[0].ty, quote!(#input_ident(this)))
            }
            Fields::Named(fields) if fields.named.len() == 1 => {
                let field = fields.named.first().unwrap();
                let field_name = field.ident.as_ref().unwrap();
                (&field.ty, quote!(#input_ident { #field_name: this }))
            }
            _ => {
                return Err(syn::Error::new_spanned(
                    &data.fields,
                    "SystemInput derive requires a tuple or named struct with exactly one field",
                ));
            }
        },
        _ => {
            return Err(syn::Error::new_spanned(
                &input.ident,
                "SystemInput derive requires a struct",
            ));
        }
    };

    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    let expanded = quote! {
        impl #impl_generics ::usf_ecs::__private::SystemInput
            for #input_ident #type_generics #where_clause
        {
            type Param<'i> = #input_ident #type_generics;
            type Inner<'i> = #field_type;

            fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
                #construct
            }
        }

        impl #impl_generics ::usf_ecs::SystemInput
            for #input_ident #type_generics #where_clause
        {
            type Param<'i> = #input_ident #type_generics;
            type Inner<'i> = #field_type;

            fn wrap(this: Self::Inner<'_>) -> Self::Param<'_> {
                #construct
            }
        }
    };

    Ok(expanded)
}
