//! `type = "duration"` support: per-backend value parser / formatter, feature gating, and
//! compile-time validation of defaults.
use proc_macro2::TokenStream;
use quote::quote;
use rclap_core::{
    CHRONO_DURATION, DURATION, JIFF_DURATION, Spec,
    duration::{self, parse_for},
};

struct Backend {
    /// Name used in `backend = "..."` and, for chrono/jiff, the `rclap` feature.
    name: &'static str,
    parse: &'static str,
    format: &'static str,
    enabled: bool,
    /// Range / sign rules, shared with the runtime parsers.
    kind: duration::Backend,
}

/// The backend of a duration field (`T` or `Vec<T>`), or `None` for any other type.
fn backend(field_type: &str) -> Option<Backend> {
    let elem = field_type
        .strip_prefix("Vec<")
        .and_then(|t| t.strip_suffix('>'))
        .unwrap_or(field_type);
    let backend = if elem == DURATION {
        Backend {
            name: "std",
            parse: "rclap::duration::parse_std",
            format: "rclap::duration::format_std",
            enabled: true,
            kind: duration::Backend::Std,
        }
    } else if elem == CHRONO_DURATION {
        Backend {
            name: "chrono",
            parse: "rclap::duration::parse_chrono",
            format: "rclap::duration::format_chrono",
            enabled: cfg!(feature = "chrono"),
            kind: duration::Backend::Chrono,
        }
    } else if elem == JIFF_DURATION {
        Backend {
            name: "jiff",
            parse: "rclap::duration::parse_jiff",
            format: "rclap::duration::format_jiff",
            enabled: cfg!(feature = "jiff"),
            kind: duration::Backend::Jiff,
        }
    } else {
        return None;
    };
    Some(backend)
}

pub(crate) fn is_duration(field_type: &str) -> bool {
    backend(field_type).is_some()
}

/// chrono/jiff durations need the matching `rclap` feature; secrets are not supported because
/// the value parser yields the bare duration type.
pub(crate) fn check_field(field: &Spec) {
    let Some(b) = backend(&field.field_type) else {
        return;
    };
    assert!(
        b.enabled,
        "Field `{}` uses `backend = \"{}\"`, which requires the `{}` feature: \
         rclap = {{ version = \"...\", features = [\"{}\"] }}",
        field.id, b.name, b.name, b.name
    );
    assert!(
        !field.secret,
        "Field `{}`: `secret = true` is not supported for `type = \"duration\"`",
        field.id
    );
}

/// `value_parser = rclap::duration::parse_*` for duration fields.
pub(crate) fn value_parser(field: &Spec) -> Option<TokenStream> {
    let b = backend(&field.field_type)?;
    let parse: TokenStream = b.parse.parse().unwrap();
    Some(quote! { value_parser = #parse })
}

/// `rclap::duration::format_*(value)` for a duration element type, `None` otherwise.
/// `value` must be a reference to the duration.
pub(crate) fn format_expr(elem_type: &str, value: &TokenStream) -> Option<TokenStream> {
    let b = backend(elem_type)?;
    let format: TokenStream = b.format.parse().unwrap();
    Some(quote! { #format(#value) })
}

/// Rejects a default that is malformed or outside the backend's range at compile time, with the
/// same check (`rclap_core::duration::parse_for`) the runtime parser applies.
pub(crate) fn check_default(field: &Spec, value: &str) {
    let Some(b) = backend(&field.field_type) else {
        return;
    };
    if let Err(e) = parse_for(value, b.kind) {
        panic!("Invalid duration default in field `{}`: {e}", field.id);
    }
}
