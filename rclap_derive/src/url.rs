//! `type = "url"` support: feature gating and compile-time validation of defaults.
use rclap_core::{Spec, URL};

/// Rejects an unparsable `url` default at compile time instead of at the first `parse()`.
#[cfg(feature = "url")]
pub(crate) fn check_url_default(value: &str, field: &str) {
    if let Err(e) = url::Url::parse(value) {
        panic!("Invalid url default `{value}` in field `{field}`: {e}");
    }
}
#[cfg(not(feature = "url"))]
pub(crate) fn check_url_default(_value: &str, _field: &str) {}

/// `rclap::Url` only exists with the `url` feature; fail with a clear message instead of an
/// unresolved-path error in the generated code.
pub(crate) fn check_url_feature(field: &Spec) {
    let is_url = field.field_type == URL || field.field_type == format!("Vec<{URL}>");
    assert!(
        !is_url || cfg!(feature = "url"),
        "Field `{}` has type `url`, which requires the `url` feature: \
         rclap = {{ version = \"...\", features = [\"url\"] }}",
        field.id
    );
}
