mod config_attr;
mod defaults;
mod duration;
mod enums;
mod fields;
mod iter_map;
mod nonzero;
mod url;

use proc_macro2::TokenStream;
use quote::quote;
use rclap_core::{ConfigSpec, GenericSpec, Spec};
use syn::parse_macro_input;

use crate::{
    config_attr::ConfigAttr, enums::generate_enum, fields::generate_single_struct,
    iter_map::generate_iter_map_impl,
};
#[proc_macro_attribute]
pub fn config(
    args: proc_macro::TokenStream,
    input: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    let config_attr = parse_macro_input!(args as ConfigAttr);
    let input_parsed = parse_macro_input!(input as syn::ItemStruct);
    let struct_name = &input_parsed.ident;
    let struct_def: String = quote! {#struct_name}.to_string().to_lowercase();
    let config_spec: ConfigSpec = ConfigSpec::from_file(&config_attr.full_path(), &struct_def)
        .unwrap_or_else(|e| panic!("Failed to parse Toml config: {e}"));

    generate_struct(&config_spec, struct_name, &config_attr).into()
}

fn generate_struct(
    config_spec: &ConfigSpec,
    struct_name: &proc_macro2::Ident,
    config_attr: &ConfigAttr,
) -> TokenStream {
    let mut all_structs = Vec::new();
    let mut all_iter_map_impls = Vec::new();

    let main_struct =
        generate_single_struct(struct_name, &config_spec.fields, &config_attr.extra_derives);
    all_structs.push(main_struct);

    let main_iter_map = generate_iter_map_impl(struct_name, &config_spec.fields);
    all_iter_map_impls.push(main_iter_map);

    collect_subtypes(
        &config_spec.fields,
        &mut all_structs,
        &config_attr.extra_derives,
        &mut all_iter_map_impls,
    );
    let private_mod_name = syn::Ident::new(
        &struct_name.to_string().to_lowercase(),
        proc_macro2::Span::call_site(),
    );
    let export = if config_attr.export {
        quote! {
           pub use #private_mod_name::*;
        }
    } else {
        quote! {}
    };
    quote! {

      pub mod #private_mod_name {
            use clap::{Parser, ValueEnum};
            use rclap::Secret;
            use rclap::StringSecret;
            #(#all_structs)*
            #(#all_iter_map_impls)*

        impl #struct_name {
            pub fn parse() -> Self {
                <Self as Parser>::parse()
            }

            pub fn try_parse() -> Result<Self, clap::Error> {
                <Self as Parser>::try_parse()
            }

            pub fn parse_from<I, T>(itr: I) -> Self
            where
                I: IntoIterator<Item = T>,
                T: Into<std::ffi::OsString> + Clone,
            {
                <Self as Parser>::parse_from(itr)
            }}
        }

       pub use #private_mod_name::#struct_name;
       #export
    }
}

fn collect_subtypes(
    fields: &[Spec],
    items: &mut Vec<TokenStream>,
    extra_derives: &[syn::Path],
    iter_map_impls: &mut Vec<TokenStream>,
) {
    for field in fields {
        match &field.variant {
            GenericSpec::SubtypeSpec(subtype_spec) => {
                let struct_name = &field.field_type;
                let struct_ident = syn::Ident::new(struct_name, proc_macro2::Span::call_site());
                let subtype_struct =
                    generate_single_struct(&struct_ident, subtype_spec, extra_derives);
                items.push(subtype_struct);
                let iter_map = generate_iter_map_impl(&struct_ident, subtype_spec);
                iter_map_impls.push(iter_map);
                collect_subtypes(subtype_spec, items, extra_derives, iter_map_impls);
            }
            GenericSpec::EnumSpec(enum_spec) if enum_spec.variants.is_empty() => {}
            GenericSpec::EnumSpec(enum_spec) => {
                let enum_ident =
                    syn::Ident::new(&enum_spec.enum_name, proc_macro2::Span::call_site());
                let enum_item = generate_enum(&enum_ident, enum_spec, extra_derives);
                items.push(enum_item);
            }
            _ => {}
        }
    }
}
