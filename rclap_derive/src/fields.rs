//! Struct generation: one `clap::Parser` struct per config table, one field per entry.
use proc_macro2::TokenStream;
use quote::quote;
use rclap_core::{GenericSpec, Spec};

use crate::{defaults, duration, enums, nonzero, url::check_url_feature};

pub(crate) fn generate_single_struct(
    struct_ident: &proc_macro2::Ident,
    fields: &[Spec],
    extra_derives: &[syn::Path],
) -> TokenStream {
    let field_definitions = fields.iter().map(generate_field);

    let derives = quote! { #[derive(Debug, Clone, PartialEq,  Parser)] };
    let extra_derives = if extra_derives.is_empty() {
        quote! {}
    } else {
        quote! {
            #[derive(#(#extra_derives),*)]
        }
    };

    quote! {
        #derives
        #extra_derives
        pub struct #struct_ident {
            #(#field_definitions)*
        }
    }
}

fn generate_field(field: &Spec) -> TokenStream {
    check_url_feature(field);
    duration::check_field(field);
    nonzero::check_field(field);
    let field_name = syn::Ident::new(&field.name, proc_macro2::Span::call_site());
    let field_type: TokenStream = field.field_type.parse().expect("Invalid type in config");

    let mut attributes = vec![];

    let mut arg_params = vec![];
    if let Some(doc) = &field.doc {
        attributes.push(quote! { #[doc = #doc] });
        arg_params.push(quote! { help = #doc });
    }

    let id = &field.id;
    arg_params.push(quote! { id = #id });
    match &field.variant {
        GenericSpec::VecSpec(f) => {
            arg_params.extend(duration::value_parser(field));
            arg_params.extend(defaults::vec_default(field, f));
            if let Some(env) = &f.env {
                arg_params.push(quote! { env = #env });
                arg_params.push(quote! { value_delimiter = ',' });
            }
            push_flags(&mut arg_params, id, f.long_arg.as_deref(), f.short_arg);
            attributes.push(quote! { #[arg(#(#arg_params),*)] });
        }
        GenericSpec::FieldSpec(f) => {
            arg_params.extend(duration::value_parser(field));
            arg_params.extend(defaults::scalar_default(field, f));
            if let Some(env) = &f.env {
                arg_params.push(quote! { env = #env });
            }
            push_flags(&mut arg_params, id, f.long_arg.as_deref(), f.short_arg);
            attributes.push(quote! { #[arg(#(#arg_params),*)] });
        }
        GenericSpec::EnumSpec(e) => {
            enums::enum_args(field, e, &mut arg_params);
            push_flags(&mut arg_params, id, e.long_arg.as_deref(), e.short_arg);
            attributes.push(quote! { #[arg(#(#arg_params),*)] });
        }
        GenericSpec::SubtypeSpec(_) | GenericSpec::ExternalSpec(_) => {
            attributes.push(quote! { #[command(flatten)] });
        }
    }

    let field_type = if field.secret && field.field_type == "String" {
        quote! { StringSecret }
    } else if field.secret {
        quote! {
        Secret<#field_type> }
    } else {
        field_type
    };

    if field.optional {
        quote! {
            #(#attributes)*
            pub #field_name: Option<#field_type>,
        }
    } else {
        quote! {
            #(#attributes)*
            pub #field_name: #field_type,
        }
    }
}

/// `long` defaults to the field id; `short` is only set when configured.
fn push_flags(
    arg_params: &mut Vec<TokenStream>,
    id: &str,
    long: Option<&str>,
    short: Option<char>,
) {
    let long = long.unwrap_or(id);
    arg_params.push(quote! { long = #long });
    if let Some(s) = short {
        arg_params.push(quote! { short = #s });
    }
}
