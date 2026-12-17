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

pub use rclap_core::duration::{Backend, DurationError, format_nanos, parse_for, parse_nanos};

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
    // Range (incl. sign) checked by `parse_for`, the same check used for compile-time defaults.
    let nanos = parse_for(s, Backend::Std)?;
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
    let nanos = parse_for(s, Backend::Chrono)?;
    let out_of_range = || DurationError::new(s, "out of range for chrono::TimeDelta");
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
    let nanos = parse_for(s, Backend::Jiff)?;
    let (secs, sub) = split(nanos);
    let secs = i64::try_from(secs)
        .map_err(|_| DurationError::new(s, "out of range for jiff::SignedDuration"))?;
    // `sub` has the same sign as `secs` and |sub| < 1e9, so `new` cannot overflow.
    Ok(jiff::SignedDuration::new(secs, sub as i32))
}

/// Formats a [`jiff::SignedDuration`] in the syntax [`parse_jiff`] accepts.
#[cfg(feature = "jiff")]
#[must_use]
pub fn format_jiff(d: &jiff::SignedDuration) -> String {
    format_nanos(d.as_nanos())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hardcoded `Backend::range` must match each type's real limits.
    #[test]
    fn backend_ranges_match_types() {
        let max = std::time::Duration::MAX;
        assert_eq!(
            Backend::Std.range().1,
            i128::from(max.as_secs()) * NANOS_PER_SEC + i128::from(max.subsec_nanos())
        );
        assert_eq!(parse_std(&format_std(&max)), Ok(max));
    }

    #[cfg(feature = "chrono")]
    #[test]
    fn chrono_range_matches_type() {
        let (min, max) = Backend::Chrono.range();
        assert_eq!(parse_chrono(&format_nanos(max)), Ok(chrono::TimeDelta::MAX));
        assert_eq!(parse_chrono(&format_nanos(min)), Ok(chrono::TimeDelta::MIN));
        assert_eq!(format_chrono(&chrono::TimeDelta::MAX), format_nanos(max));
    }

    #[cfg(feature = "jiff")]
    #[test]
    fn jiff_range_matches_type() {
        let (min, max) = Backend::Jiff.range();
        assert_eq!(
            parse_jiff(&format_nanos(max)),
            Ok(jiff::SignedDuration::MAX)
        );
        assert_eq!(
            parse_jiff(&format_nanos(min)),
            Ok(jiff::SignedDuration::MIN)
        );
    }
}
