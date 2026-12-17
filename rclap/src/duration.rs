//! Parsing and formatting for `type = "duration"` fields.
//!
//! Every backend accepts the same syntax: an optional sign and one or more `<integer><unit>` parts,
//! e.g. `5s`, `250ms`, `1h30m`, `1h 30m`, `-2s` (units `ns`, `us`/`µs`, `ms`, `s`, `m`, `h`, `d`).
//! The generated code uses the `parse_*` functions as clap value parsers and the `format_*`
//! functions in `iter_map()`, which writes values back in that syntax.
//!
//! | `backend`         | Rust type                  | Feature  |
//! |-------------------|----------------------------|----------|
//! | `std` (default)   | `std::time::Duration`      | —        |
//! | `chrono`          | `chrono::TimeDelta`        | `chrono` |
//! | `jiff`            | `jiff::SignedDuration`     | `jiff`   |

pub use rclap_core::duration::{DurationError, format_nanos, parse_nanos};

const NANOS_PER_SEC: i128 = 1_000_000_000;

/// Splits signed nanoseconds into whole seconds and a same-sign sub-second part.
fn split(nanos: i128) -> (i128, i128) {
    (nanos / NANOS_PER_SEC, nanos % NANOS_PER_SEC)
}

/// Parses into [`std::time::Duration`] (`backend = "std"`, the default).
///
/// # Errors
/// Malformed input, a negative duration, or one too large for `Duration`.
pub fn parse_std(s: &str) -> Result<std::time::Duration, DurationError> {
    let nanos = parse_nanos(s)?;
    if nanos < 0 {
        return Err(DurationError::new(
            s,
            "negative durations need `backend = \"chrono\"` or `\"jiff\"`",
        ));
    }
    let (secs, sub) = split(nanos);
    let secs = u64::try_from(secs).map_err(|_| DurationError::new(s, "duration too large"))?;
    // `sub` is in 0..1e9, so the cast is lossless.
    Ok(std::time::Duration::new(secs, sub as u32))
}

/// Formats a [`std::time::Duration`] in the syntax [`parse_std`] accepts.
#[must_use]
pub fn format_std(d: &std::time::Duration) -> String {
    format_nanos(i128::from(d.as_secs()) * NANOS_PER_SEC + i128::from(d.subsec_nanos()))
}

/// Parses into [`chrono::TimeDelta`] (`backend = "chrono"`).
///
/// # Errors
/// Malformed input or a duration outside `TimeDelta`'s range.
#[cfg(feature = "chrono")]
pub fn parse_chrono(s: &str) -> Result<chrono::TimeDelta, DurationError> {
    let nanos = parse_nanos(s)?;
    let out_of_range = || DurationError::new(s, "duration out of range for chrono::TimeDelta");
    // `TimeDelta::new` wants a non-negative sub-second part.
    let secs = i64::try_from(nanos.div_euclid(NANOS_PER_SEC)).map_err(|_| out_of_range())?;
    let sub = nanos.rem_euclid(NANOS_PER_SEC) as u32;
    chrono::TimeDelta::new(secs, sub).ok_or_else(out_of_range)
}

/// Formats a [`chrono::TimeDelta`] in the syntax [`parse_chrono`] accepts.
#[cfg(feature = "chrono")]
#[must_use]
pub fn format_chrono(d: &chrono::TimeDelta) -> String {
    // `subsec_nanos` carries the same sign as the whole duration.
    format_nanos(i128::from(d.num_seconds()) * NANOS_PER_SEC + i128::from(d.subsec_nanos()))
}

/// Parses into [`jiff::SignedDuration`] (`backend = "jiff"`).
///
/// # Errors
/// Malformed input or a duration outside `SignedDuration`'s range.
#[cfg(feature = "jiff")]
pub fn parse_jiff(s: &str) -> Result<jiff::SignedDuration, DurationError> {
    let nanos = parse_nanos(s)?;
    let (secs, sub) = split(nanos);
    let secs = i64::try_from(secs)
        .map_err(|_| DurationError::new(s, "duration out of range for jiff::SignedDuration"))?;
    // `sub` has the same sign as `secs` and |sub| < 1e9, so `new` cannot overflow.
    Ok(jiff::SignedDuration::new(secs, sub as i32))
}

/// Formats a [`jiff::SignedDuration`] in the syntax [`parse_jiff`] accepts.
#[cfg(feature = "jiff")]
#[must_use]
pub fn format_jiff(d: &jiff::SignedDuration) -> String {
    format_nanos(d.as_nanos())
}
