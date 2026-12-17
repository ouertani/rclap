//! Enum fields: clap arguments for `enum = ...` fields and generation of inline enums.
use proc_macro2::TokenStream;
use quote::quote;
use rclap_core::{EnumField, Spec};

/// clap arguments specific to an enum field (value parsing, case, defaults, env, delimiter).
pub(crate) fn enum_args(field: &Spec, e: &EnumField, arg_params: &mut Vec<TokenStream>) {
    arg_params.push(quote! { value_enum });
    if !e.case_sensitive {
        arg_params.push(quote! { ignore_case = true });
    }
    let enum_ty: TokenStream = e.enum_name.parse().expect("Invalid enum path");
    let variant_expr = |v: &str| {
        let ident = e
            .default_ident(v)
            .unwrap_or_else(|| panic!("Invalid enum variant `{v}` in default of `{}`", field.name));
        // `parse_str` (unlike `Ident::new`) accepts raw identifiers such as `r#type`.
        let variant: syn::Ident = syn::parse_str(&ident).unwrap_or_else(|_| {
            panic!("Invalid enum variant `{v}` in default of `{}`", field.name)
        });
        quote! { #enum_ty::#variant }
    };
    if let Some(default) = &e.default {
        let default_value = variant_expr(default);
        arg_params.push(quote! { default_value_t = #default_value });
    }
    if let Some(defaults) = &e.vec_default {
        let default_values = defaults.iter().map(|d| variant_expr(d));
        arg_params.push(quote! { default_values_t = vec![#(#default_values),*] });
    }
    if let Some(env) = &e.env {
        arg_params.push(quote! { env = #env });
    }
    if e.is_vec {
        arg_params.push(quote! { value_delimiter = ',' });
    }
}

/// Generates an inline enum (`enum = "Name"` + `variants`) with its `ValueEnum` and `Display`.
pub(crate) fn generate_enum(
    enum_ident: &proc_macro2::Ident,
    enum_spec: &EnumField,
    extra_derives: &[syn::Path],
) -> TokenStream {
    let variant_ident = |variant_name: &str| -> syn::Ident {
        let ident = EnumField::variant_ident(variant_name);
        syn::parse_str(&ident).unwrap_or_else(|_| {
            panic!(
                "Invalid enum variant `{variant_name}` in `{enum_ident}`: `{ident}` is not a valid Rust identifier"
            )
        })
    };
    // Serde keeps the TOML spelling too when the enum derives Serialize/Deserialize.
    let has_serde = extra_derives.iter().any(|p| {
        p.segments
            .last()
            .is_some_and(|s| s.ident == "Serialize" || s.ident == "Deserialize")
    });
    let variants: Vec<TokenStream> = enum_spec
        .variants
        .iter()
        .map(|variant_name| {
            let variant_ident = variant_ident(variant_name);
            let serde_rename = if has_serde {
                quote! { #[serde(rename = #variant_name)] }
            } else {
                quote! {}
            };
            quote! {
                #[value(name = #variant_name)]
                #serde_rename
                #variant_ident,
            }
        })
        .collect();

    let display_arms: Vec<TokenStream> = enum_spec
        .variants
        .iter()
        .map(|variant_name| {
            let variant_ident = variant_ident(variant_name);
            quote! {
                #enum_ident::#variant_ident => write!(f, #variant_name),
            }
        })
        .collect();

    let derives = quote! {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
    };
    let extra_derives_attr = if extra_derives.is_empty() {
        quote! {}
    } else {
        quote! {
            #[derive(#(#extra_derives),*)]
        }
    };
    //TODO: make rename_all configurable
    let enum_attributes = quote! {
        #[clap(rename_all = "verbatim")]
    };

    quote! {
           #derives
           #extra_derives_attr
           #enum_attributes
           pub enum #enum_ident {
               #(#variants)*
           }
        impl std::fmt::Display for #enum_ident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                   match self {
                       #(#display_arms)*
                   }
               }
           }
       }
}
