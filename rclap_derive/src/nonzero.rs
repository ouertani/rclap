//! `type = "nonzero_<int>"` support: compile-time validation of defaults.
//!
//! The fields are `std::num::NonZero*`, parsed at runtime through their `FromStr`, which rejects
//! `0`; defaults are passed to clap as strings and checked here first.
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
        // usize: assume 64-bit here; a narrower target still rejects overflow at runtime.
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
    let Ok(n) = value.trim().parse::<i128>() else {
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
