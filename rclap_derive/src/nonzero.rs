//! `type = "nonzero_<int>"` support: compile-time validation of defaults.
//!
//! The fields are `std::num::NonZero*`, parsed at runtime through their `FromStr`, which rejects
//! `0`; defaults are passed to clap as strings and checked here first.
use proc_macro2::{Literal, TokenStream};
use quote::quote;
use rclap_core::{Spec, nonzero_int};

pub(crate) fn is_nonzero(field_type: &str) -> bool {
    nonzero_int(field_type).is_some()
}

/// `secret = true` would need `secrecy::CloneableSecret` for `NonZero*` with the `secrecy`
/// feature, which can't be provided (orphan rule); reject it the same way with and without it.
pub(crate) fn check_field(field: &Spec) {
    assert!(
        !(field.secret && is_nonzero(&field.field_type)),
        "Field `{}`: `secret = true` is not supported for non-zero types",
        field.id
    );
}

/// Range of the integer behind a non-zero type.
fn range(int: &str) -> (i128, i128) {
    match int {
        "i8" => (i8::MIN.into(), i8::MAX.into()),
        "i16" => (i16::MIN.into(), i16::MAX.into()),
        "i32" => (i32::MIN.into(), i32::MAX.into()),
        "i64" | "isize" => (i64::MIN.into(), i64::MAX.into()),
        "u8" => (0, u8::MAX.into()),
        "u16" => (0, u16::MAX.into()),
        "u32" => (0, u32::MAX.into()),
        // usize: the widest possible bound here; `default_expr` adds a check evaluated for the
        // actual target, since the macro host's pointer width says nothing when cross-compiling.
        _ => (0, u64::MAX.into()),
    }
}

/// Rejects a default that is zero, out of range or not an integer, naming the field.
pub(crate) fn check_default(field: &Spec, value: &str) {
    let Some(int) = nonzero_int(&field.field_type) else {
        return;
    };
    let invalid = |reason: &str| -> ! {
        panic!(
            "Invalid default `{value}` in field `{}` (nonzero_{int}): {reason}",
            field.id
        )
    };
    // Untrimmed, like the runtime `FromStr` (`" 8 "` must fail here too).
    let Ok(n) = value.parse::<i128>() else {
        invalid("not an integer");
    };
    if n == 0 {
        invalid("must not be zero");
    }
    let (min, max) = range(int);
    if n < min || n > max {
        // Unsigned ranges start at 1: zero is never valid.
        let shown_min = if min == 0 { 1 } else { min };
        invalid(&format!("out of range {shown_min}..={max}"));
    }
}

/// The default as a clap argument expression. For `usize`/`isize` it is the string wrapped in a
/// block whose `const` assertion checks the value against the *target's* pointer width at compile
/// time; every other type gets the plain string. Call after [`check_default`].
pub(crate) fn default_expr(field: &Spec, value: &str) -> TokenStream {
    let int = nonzero_int(&field.field_type);
    let ty = match int {
        Some("usize") => quote! { usize },
        Some("isize") => quote! { isize },
        _ => return quote! { #value },
    };
    let n: i128 = value.parse().expect("validated by check_default");
    let lit = Literal::i128_unsuffixed(n);
    let msg = format!(
        "Invalid default `{value}` in field `{}` (nonzero_{}): out of range for the target's {}",
        field.id,
        int.unwrap_or_default(),
        int.unwrap_or_default()
    );
    quote! {
        {
            const _: () = {
                let n: i128 = #lit;
                assert!(n >= #ty::MIN as i128 && n <= #ty::MAX as i128, #msg);
            };
            #value
        }
    }
}
