//! `default = ...` handling: turns TOML defaults into clap `default_value(s)[_t]` arguments.
use proc_macro2::{Literal, TokenStream};
use quote::quote;
use rclap_core::{Field, PATH_BUF, Spec, URL, ast::VecField};

use crate::{duration, nonzero, url::check_url_default};

/// Default for a scalar field (`type = "int"`, `"string"`, `"url"`, ...).
pub(crate) fn scalar_default(field: &Spec, f: &Field) -> Option<TokenStream> {
    let default = f.default.as_ref()?;
    if field.field_type == URL {
        check_url_default(default, &field.id);
    }
    duration::check_default(field, default);
    if nonzero::is_nonzero(&field.field_type) {
        nonzero::check_default(field, default);
        let expr = nonzero::default_expr(field, default);
        return Some(quote! { default_value = #expr });
    }
    // These are parsed from the string at runtime (`FromStr` or the field's value parser).
    let tokens = if field.field_type == "String"
        || field.field_type == PATH_BUF
        || field.field_type == URL
        || duration::is_duration(&field.field_type)
        || field.optional
        || field.secret
    {
        quote! { default_value = #default }
    } else if field.field_type == "char" {
        let c = default.chars().next().unwrap();
        quote! { default_value_t = #c }
    } else {
        let default_lit: TokenStream = default.parse().expect("Invalid default value");
        quote! { default_value_t = #default_lit }
    };
    Some(tokens)
}

/// Default for an array field (`type = "[T]"`), validated against the element type.
pub(crate) fn vec_default(field: &Spec, f: &VecField) -> Option<TokenStream> {
    let default = f.default.as_ref()?.as_array().unwrap();
    let field_type = field.field_type.as_str();
    let tokens = if default.is_empty() {
        // `default_values = []` (or `default_values_t = []`) leaves the
        // element type uninferable, so give clap a typed empty iterator.
        quote! { default_values = std::iter::empty::<&str>() }
    } else if field_type == "Vec<String>" {
        let default_tokens = default.iter().map(|v| {
            let s = v.as_str().unwrap();
            quote! { #s.to_string() }
        });
        quote! { default_values_t = vec![#(#default_tokens),*] }
    } else if field_type == "Vec<char>" {
        let default_tokens = default
            .iter()
            .map(|v| v.as_str().unwrap().chars().next().unwrap());
        quote! { default_values_t = vec![#(#default_tokens),*] }
    } else if matches!(
        field_type,
        "Vec<i8>" | "Vec<i16>" | "Vec<i32>" | "Vec<i64>" | "Vec<isize>"
    ) {
        let (min, max) = match field_type {
            "Vec<i8>" => (i64::from(i8::MIN), i64::from(i8::MAX)),
            "Vec<i16>" => (i64::from(i16::MIN), i64::from(i16::MAX)),
            "Vec<i32>" => (i64::from(i32::MIN), i64::from(i32::MAX)),
            _ => (i64::MIN, i64::MAX),
        };
        int_defaults(field_type, default.iter().map(|v| v.as_integer()), min, max)
    } else if matches!(
        field_type,
        "Vec<u8>" | "Vec<u16>" | "Vec<u32>" | "Vec<u64>" | "Vec<usize>"
    ) {
        let max: i64 = match field_type {
            "Vec<u8>" => i64::from(u8::MAX),
            "Vec<u16>" => i64::from(u16::MAX),
            "Vec<u32>" => i64::from(u32::MAX),
            _ => i64::MAX,
        };
        int_defaults(field_type, default.iter().map(|v| v.as_integer()), 0, max)
    } else if matches!(field_type, "Vec<f32>" | "Vec<f64>") {
        let default_tokens = default.iter().map(|v| {
            let f = v.as_float().unwrap_or_else(|| {
                v.as_integer()
                    .unwrap_or_else(|| panic!("Invalid float default for {field_type}"))
                    as f64
            });
            Literal::f64_unsuffixed(f)
        });
        quote! { default_values_t = [#(#default_tokens),*] }
    } else if field_type == "Vec<bool>" {
        let default_tokens = default.iter().map(|v| v.as_bool().unwrap());
        quote! { default_values_t = [#(#default_tokens),*] }
    } else if field_type == format!("Vec<{URL}>") {
        let defaults = default.iter().map(|v| {
            let v = v
                .as_str()
                .unwrap_or_else(|| panic!("Invalid url default for `{}`", field.id));
            check_url_default(v, &field.id);
            v
        });
        quote! { default_values = [#(#defaults),*] }
    } else if field_type == format!("Vec<{PATH_BUF}>") {
        let defaults = default.iter().map(|v| {
            v.as_str()
                .unwrap_or_else(|| panic!("Invalid path default for `{}`", field.id))
        });
        quote! { default_values = [#(#defaults),*] }
    } else if nonzero::is_nonzero(field_type) {
        // No `NonZero*` literal exists, so pass the checked integers to clap as strings.
        // Elements may be TOML integers or strings: TOML integers stop at i64::MAX, so larger
        // `nonzero_u64`/`usize` values can only be written as strings (`["18446744073709551615"]`).
        let defaults: Vec<TokenStream> = default
            .iter()
            .map(|v| {
                let v = if let Some(i) = v.as_integer() {
                    i.to_string()
                } else if let Some(s) = v.as_str() {
                    s.to_string()
                } else {
                    // Floats, bools, ...: keep the TOML spelling so the error names it.
                    v.to_string()
                };
                nonzero::check_default(field, &v);
                nonzero::default_expr(field, &v)
            })
            .collect();
        quote! { default_values = [#(#defaults),*] }
    } else if duration::is_duration(field_type) {
        let defaults = default.iter().map(|v| {
            let v = v
                .as_str()
                .unwrap_or_else(|| panic!("Invalid duration default for `{}`", field.id));
            duration::check_default(field, v);
            v
        });
        quote! { default_values = [#(#defaults),*] }
    } else {
        panic!("Unsupported Vec default type");
    };
    Some(tokens)
}

/// Integer array defaults, range-checked against the element type at compile time.
fn int_defaults(
    field_type: &str,
    default: impl Iterator<Item = Option<i64>>,
    min: i64,
    max: i64,
) -> TokenStream {
    let default_tokens = default.map(|v| {
        let v = v.unwrap_or_else(|| panic!("Invalid integer default for {field_type}"));
        assert!(
            !(v < min || v > max),
            "Default value {v} out of range for {field_type}"
        );
        Literal::i64_unsuffixed(v)
    });
    quote! { default_values_t = [#(#default_tokens),*] }
}
