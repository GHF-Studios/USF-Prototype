use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, GenericParam, Lifetime, parse_quote};

pub fn derive(input: DeriveInput) -> TokenStream {
    let name = &input.ident;
    let visibility = &input.vis;
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) if !fields.named.is_empty() => &fields.named,
            _ => {
                return syn::Error::new_spanned(
                    name,
                    "QueryData can only be derived for structs with named fields",
                )
                .to_compile_error();
            }
        },
        _ => {
            return syn::Error::new_spanned(name, "QueryData can only be derived for structs")
                .to_compile_error();
        }
    };

    let mut mutable = false;
    for attribute in input
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("query_data"))
    {
        if let Err(error) = attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("mutable") {
                mutable = true;
                Ok(())
            } else {
                Err(meta.error("unsupported query_data option"))
            }
        }) {
            return error.to_compile_error();
        }
    }

    let field_names: Vec<_> = fields
        .iter()
        .map(|field| field.ident.as_ref().expect("named fields"))
        .collect();
    let field_types: Vec<_> = fields.iter().map(|field| &field.ty).collect();
    let query_item = format_ident!("{}Item", name);
    let mutable_item = format_ident!("{}MutItem", name);
    let storage_ident = syn::Ident::new("__UsfStorage", Span::call_site());
    let item_lifetime = Lifetime::new("'__usf_query", Span::call_site());
    let (_, type_generics, _) = input.generics.split_for_impl();
    let descriptor_type = quote!(#name #type_generics);
    let original_args: Vec<_> = input
        .generics
        .params
        .iter()
        .map(|parameter| match parameter {
            GenericParam::Lifetime(parameter) => {
                let lifetime = &parameter.lifetime;
                quote!(#lifetime)
            }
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
    if input.generics.lifetimes().next().is_some() {
        return syn::Error::new_spanned(
            &input.generics,
            "QueryData descriptors cannot have lifetime parameters; use 'static field types",
        )
        .to_compile_error();
    }

    let mut query_generics = input.generics.clone();
    query_generics.params.push(GenericParam::Type(
        parse_quote!(#storage_ident: ::usf_ecs::Storage),
    ));
    for field_type in &field_types {
        query_generics
            .make_where_clause()
            .predicates
            .push(parse_quote!(#field_type: ::usf_ecs::QueryData<#storage_ident>));
    }
    let (query_impl_generics, _, query_where_clause) = query_generics.split_for_impl();
    let query_item_type = quote!(#query_item<#item_lifetime, #(#original_args,)* #storage_ident>);
    let backend_tuple = quote!((#(<#field_types as ::usf_ecs::__private::QueryDataBackend<#storage_ident>>::Backend,)*));
    let backend_locals: Vec<_> = field_names
        .iter()
        .map(|field| format_ident!("__usf_field_{}", field))
        .collect();
    let original_params: Vec<_> = input
        .generics
        .params
        .iter()
        .map(|param| quote!(#param))
        .collect();
    let item_generics =
        quote!(<#item_lifetime, #(#original_params,)* #storage_ident: ::usf_ecs::Storage>);

    let item_fields = fields.iter().zip(&field_types).map(|(field, field_type)| {
        let field_name = field.ident.as_ref().expect("named fields");
        let field_visibility = &field.vis;
        let docs = field
            .attrs
            .iter()
            .filter(|attribute| attribute.path().is_ident("doc"));
        quote! {
            #(#docs)*
            #field_visibility #field_name:
                <#field_type as ::usf_ecs::__private::QueryDataBackend<#storage_ident>>::Item<#item_lifetime>
        }
    });
    let item_bounds = query_generics.where_clause.as_ref();
    let item_definition = quote! {
        #visibility struct #query_item #item_generics
        #item_bounds
        {
            #(#item_fields,)*
        }
    };

    let read_fields = field_names
        .iter()
        .zip(&field_types)
        .zip(&backend_locals)
        .map(|((field, field_type), local)| {
            quote!(#field: <#field_type as ::usf_ecs::__private::QueryDataBackend<#storage_ident>>::map_read(#local))
        });
    let map_read = quote! {
        let (#(#backend_locals,)*) = item;
        #query_item { #(#read_fields,)* }
    };

    let mutable_impl = if mutable {
        let mut mutable_generics = input.generics.clone();
        mutable_generics.params.push(GenericParam::Type(
            parse_quote!(#storage_ident: ::usf_ecs::Storage),
        ));
        for field_type in &field_types {
            mutable_generics
                .make_where_clause()
                .predicates
                .push(parse_quote!(#field_type: ::usf_ecs::MutableQueryData<#storage_ident>));
        }
        let (mutable_impl_generics, _, mutable_where_clause) = mutable_generics.split_for_impl();
        let mutable_item_type =
            quote!(#mutable_item<#item_lifetime, #(#original_args,)* #storage_ident>);
        let mutable_fields = fields.iter().zip(&field_types).map(|(field, field_type)| {
            let field_name = field.ident.as_ref().expect("named fields");
            let field_visibility = &field.vis;
            let docs = field.attrs.iter().filter(|attribute| attribute.path().is_ident("doc"));
            quote! {
                #(#docs)*
                #field_visibility #field_name:
                    <#field_type as ::usf_ecs::__private::MutableQueryDataBackend<#storage_ident>>::MutItem<#item_lifetime>
            }
        });
        let mutable_definition = quote! {
            #visibility struct #mutable_item #item_generics
            #mutable_where_clause
            {
                #(#mutable_fields,)*
            }
        };
        let mutable_bindings = field_names
            .iter()
            .zip(&field_types)
            .zip(&backend_locals)
            .map(|((field, field_type), local)| {
                quote!(#field: <#field_type as ::usf_ecs::__private::MutableQueryDataBackend<#storage_ident>>::map_mut(#local))
            });
        quote! {
            #mutable_definition
            impl #mutable_impl_generics ::usf_ecs::__private::MutableQueryDataBackend<#storage_ident> for #descriptor_type
            #mutable_where_clause
            {
                type MutItem<#item_lifetime> = #mutable_item_type;
                fn map_mut<'__world, '__state>(
                    item: <Self::Backend as ::usf_ecs::__private::BackendQueryData>::Item<'__world, '__state>,
                ) -> Self::MutItem<'__world>
                where Self::Backend: '__world + '__state {
                    let (#(#backend_locals,)*) = item;
                    #mutable_item { #(#mutable_bindings,)* }
                }
            }
        }
    } else {
        // A read-only authored query shape is also valid behind the mutable
        // query APIs: the mutable API grants no additional authority when its
        // data shape only contains read access. Require the generated backend
        // itself to be read-only so `map_read` can safely produce the same
        // item for both query modes.
        let mut read_only_generics = query_generics.clone();
        for field_type in &field_types {
            let field_backend = quote!(
                <#field_type as ::usf_ecs::__private::QueryDataBackend<#storage_ident>>::Backend
            );
            read_only_generics
                .make_where_clause()
                .predicates
                .push(parse_quote!(
                    #field_backend: ::usf_ecs::__private::BackendQueryData<ReadOnly = #field_backend>
                ));
        }
        let (read_only_impl_generics, _, read_only_where_clause) =
            read_only_generics.split_for_impl();
        let read_only_fields = field_names
            .iter()
            .zip(&field_types)
            .zip(&backend_locals)
            .map(|((field, field_type), local)| {
                quote!(#field: <#field_type as ::usf_ecs::__private::QueryDataBackend<#storage_ident>>::map_read(#local))
            });
        quote! {
            impl #read_only_impl_generics ::usf_ecs::__private::MutableQueryDataBackend<#storage_ident>
                for #descriptor_type
                #read_only_where_clause
            {
                type MutItem<#item_lifetime> = #query_item_type;

                fn map_mut<'__world, '__state>(
                    item: <Self::Backend as ::usf_ecs::__private::BackendQueryData>::Item<'__world, '__state>,
                ) -> Self::MutItem<'__world>
                where Self::Backend: '__world + '__state {
                    let (#(#backend_locals,)*) = item;
                    #query_item { #(#read_only_fields,)* }
                }
            }
        }
    };

    quote! {
        #item_definition
        #mutable_impl
        impl #query_impl_generics ::usf_ecs::__private::QueryDataBackend<#storage_ident> for #descriptor_type
        #query_where_clause
        {
            type Backend = #backend_tuple;
            type Item<#item_lifetime> = #query_item_type;
            fn map_read<'__world, '__state>(
                item: <<Self::Backend as ::usf_ecs::__private::BackendQueryData>::ReadOnly as ::usf_ecs::__private::BackendQueryData>::Item<'__world, '__state>,
            ) -> Self::Item<'__world>
            where Self::Backend: '__world + '__state {
                #map_read
            }
        }
    }
}
