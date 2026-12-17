//! `iter_map()`: flattens a config struct into `HashMap<String, String>`.
use proc_macro2::TokenStream;
use quote::quote;
use rclap_core::{GenericSpec, PATH_BUF, Spec};

use crate::duration;

pub(crate) fn generate_iter_map_impl(
    struct_ident: &proc_macro2::Ident,
    fields: &[Spec],
) -> TokenStream {
    let entries: Vec<TokenStream> = fields
        .iter()
        .map(|field| {
            let field_name = syn::Ident::new(&field.name, proc_macro2::Span::call_site());
            let key = &field.name;

            match &field.variant {
                // Flatten subtypes recursively
                GenericSpec::SubtypeSpec(_) | GenericSpec::ExternalSpec(_) => {
                    quote! {
                        for (k, v) in self.#field_name.iter_map() {
                            map.insert(format!("{}.{}", #key, k), v);
                        }
                    }
                }
                // Vec fields: join with comma
                GenericSpec::VecSpec(_) => {
                    let elem = field
                        .field_type
                        .strip_prefix("Vec<")
                        .and_then(|t| t.strip_suffix('>'))
                        .unwrap_or(&field.field_type);
                    let item = value_to_string(elem, &quote! { v });
                    // `Option<Vec<T>>`: flatten so `v` is a `&T`, as for vec enums below.
                    let values = if field.optional {
                        quote! { self.#field_name.iter().flatten() }
                    } else {
                        quote! { self.#field_name.iter() }
                    };
                    quote! {
                        map.insert(
                            #key.to_string(),
                            #values
                                .map(|v| #item)
                                .collect::<Vec<_>>()
                                .join(","),
                        );
                    }
                }
                GenericSpec::EnumSpec(e) if e.is_vec => {
                    let values = if e.optional {
                        quote! { self.#field_name.iter().flatten() }
                    } else {
                        quote! { self.#field_name.iter() }
                    };
                    quote! {
                        map.insert(
                            #key.to_string(),
                            #values
                                .map(|e| {
                                    clap::ValueEnum::to_possible_value(e)
                                        .expect("no skipped variants")
                                        .get_name()
                                        .to_string()
                                })
                                .collect::<Vec<_>>()
                                .join(","),
                        );
                    }
                }
                GenericSpec::EnumSpec(e) => {
                    if e.optional {
                        quote! {
                            map.insert(
                                #key.to_string(),
                                self.#field_name
                                    .as_ref()
                                    .and_then(|e| clap::ValueEnum::to_possible_value(e))
                                    .map(|pv| pv.get_name().to_string())
                                    .expect("no skipped variants"),
                            );
                        }
                    } else {
                        quote! {
                            map.insert(
                                #key.to_string(),
                                clap::ValueEnum::to_possible_value(&self.#field_name)
                                    .expect("no skipped variants")
                                    .get_name()
                                    .to_string(),
                            );
                        }
                    }
                }
                // Optional fields
                _ if field.optional => {
                    let item = value_to_string(&field.field_type, &quote! { v });
                    quote! {
                        map.insert(
                            #key.to_string(),
                            self.#field_name
                                .as_ref()
                                .map(|v| #item)
                                .unwrap_or_default(),
                        );
                    }
                }
                _ if field.field_type == PATH_BUF || duration::is_duration(&field.field_type) => {
                    let item = value_to_string(&field.field_type, &quote! { &self.#field_name });
                    quote! {
                        map.insert(#key.to_string(), #item);
                    }
                }
                // Secret fields: use expose_secret()
                _ if field.secret => {
                    quote! {
                        map.insert(#key.to_string(), self.#field_name.expose_secret().to_string());
                    }
                }

                // All other scalar / enum fields
                GenericSpec::FieldSpec(_) => {
                    quote! {
                        map.insert(#key.to_string(), self.#field_name.to_string());
                    }
                }
            }
        })
        .collect();

    quote! {
        impl #struct_ident {
            pub fn iter_map(&self) -> std::collections::HashMap<String, String> {
                let mut map = std::collections::HashMap::new();
                #(#entries)*
                map
            }
        }
    }
}

/// `String` form of one value of type `elem_type`; `value` is a reference to it.
/// `PathBuf` has no `Display` (uses `Path::display`); durations use the `rclap` formatter so the
/// output parses back (`1h30m`).
fn value_to_string(elem_type: &str, value: &TokenStream) -> TokenStream {
    if elem_type == PATH_BUF {
        quote! { (#value).display().to_string() }
    } else if let Some(format) = duration::format_expr(elem_type, value) {
        format
    } else {
        quote! { (#value).to_string() }
    }
}
