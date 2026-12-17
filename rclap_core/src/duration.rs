//! Human-readable durations shared by every `type = "duration"` backend.
//!
//! Syntax: an optional sign followed by one or more `<integer><unit>` parts, optionally separated
//! by whitespace, e.g. `5s`, `250ms`, `1h30m`, `1h 30m`, `-2s`. Units: `ns`, `us` (or `µs`), `ms`,
//! `s`, `m`, `h`, `d` (24h). A bare `0` is accepted. [`format_nanos`] writes the same syntax back.
//! The macro uses this to validate `default`s at compile time; `rclap::duration` uses it at runtime.

use std::fmt;

const NANOS_PER_SEC: i128 = 1_000_000_000;
/// Units, largest first (the order [`format_nanos`] writes them in).
const UNITS: [(&str, i128); 7] = [
    ("d", 86_400 * NANOS_PER_SEC),
    ("h", 3_600 * NANOS_PER_SEC),
    ("m", 60 * NANOS_PER_SEC),
    ("s", NANOS_PER_SEC),
    ("ms", 1_000_000),
    ("us", 1_000),
    ("ns", 1),
];
const EXPECTED_UNITS: &str = "ns, us, ms, s, m, h, d";

/// Error returned when a duration string is malformed or out of range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurationError {
    input: String,
    reason: String,
}
impl DurationError {
    pub fn new(input: &str, reason: impl Into<String>) -> Self {
        Self {
            input: input.to_string(),
            reason: reason.into(),
        }
    }
}
impl fmt::Display for DurationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid duration `{}`: {}", self.input, self.reason)
    }
}
impl std::error::Error for DurationError {}

/// Parses a duration into signed nanoseconds.
///
/// # Errors
/// Returns a [`DurationError`] for an empty string, a number without a unit, an unknown unit,
/// or a value that overflows `i128` nanoseconds.
pub fn parse_nanos(input: &str) -> Result<i128, DurationError> {
    let err = |reason: String| DurationError::new(input, reason);
    let s = input.trim();
    let (negative, mut rest) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if rest.is_empty() {
        return Err(err("empty duration".to_string()));
    }
    if rest == "0" {
        return Ok(0);
    }
    let mut total: i128 = 0;
    while !rest.is_empty() {
        let digits_end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        if digits_end == 0 {
            return Err(err(format!("expected a number at `{rest}`")));
        }
        let (digits, after) = rest.split_at(digits_end);
        let unit_end = after
            .find(|c: char| !(c.is_alphabetic()))
            .unwrap_or(after.len());
        let (unit, after) = after.split_at(unit_end);
        if unit.is_empty() {
            return Err(err(format!(
                "missing unit after `{digits}` (expected one of {EXPECTED_UNITS})"
            )));
        }
        let unit = if unit == "µs" { "us" } else { unit };
        let scale = UNITS
            .iter()
            .find(|(name, _)| *name == unit)
            .map(|(_, scale)| *scale)
            .ok_or_else(|| {
                err(format!(
                    "unknown unit `{unit}` (expected one of {EXPECTED_UNITS})"
                ))
            })?;
        let value: i128 = digits
            .parse()
            .map_err(|_| err("number too large".to_string()))?;
        total = value
            .checked_mul(scale)
            .and_then(|v| total.checked_add(v))
            .ok_or_else(|| err("duration too large".to_string()))?;
        rest = after.trim_start();
    }
    Ok(if negative { -total } else { total })
}

/// Formats signed nanoseconds in the syntax [`parse_nanos`] accepts: `1h30m`, `250ms`, `0s`.
#[must_use]
pub fn format_nanos(nanos: i128) -> String {
    if nanos == 0 {
        return "0s".to_string();
    }
    let mut out = String::new();
    if nanos < 0 {
        out.push('-');
    }
    let mut rest = nanos.unsigned_abs();
    for (name, scale) in UNITS {
        let scale = scale.unsigned_abs();
        let count = rest / scale;
        if count > 0 {
            out.push_str(&count.to_string());
            out.push_str(name);
            rest %= scale;
        }
    }
    out
}

/// The Rust type a duration field parses into (`backend = "..."`), with its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// `std::time::Duration`: `0 ..= u64::MAX` seconds plus sub-second nanos.
    Std,
    /// `chrono::TimeDelta`: `±i64::MAX` milliseconds.
    Chrono,
    /// `jiff::SignedDuration`: `i64` seconds plus same-sign sub-second nanos.
    Jiff,
}
impl Backend {
    /// Inclusive range in nanoseconds.
    #[must_use]
    pub const fn range(self) -> (i128, i128) {
        const SUB: i128 = NANOS_PER_SEC - 1;
        match self {
            Self::Std => (0, u64::MAX as i128 * NANOS_PER_SEC + SUB),
            Self::Chrono => {
                let max = i64::MAX as i128 * 1_000_000;
                (-max, max)
            }
            Self::Jiff => (
                i64::MIN as i128 * NANOS_PER_SEC - SUB,
                i64::MAX as i128 * NANOS_PER_SEC + SUB,
            ),
        }
    }
    const fn type_name(self) -> &'static str {
        match self {
            Self::Std => "std::time::Duration",
            Self::Chrono => "chrono::TimeDelta",
            Self::Jiff => "jiff::SignedDuration",
        }
    }
}

/// Parses a duration and checks it fits `backend`, returning signed nanoseconds.
/// Used both at runtime (`rclap::duration::parse_*`) and for compile-time default checks.
///
/// # Errors
/// Malformed input, or a value outside the backend's range (negative values for `Std`).
pub fn parse_for(input: &str, backend: Backend) -> Result<i128, DurationError> {
    let nanos = parse_nanos(input)?;
    let (min, max) = backend.range();
    if nanos < 0 && min == 0 {
        return Err(DurationError::new(
            input,
            "negative durations need `backend = \"chrono\"` or `\"jiff\"`",
        ));
    }
    if nanos < min || nanos > max {
        return Err(DurationError::new(
            input,
            format!("out of range for {}", backend.type_name()),
        ));
    }
    Ok(nanos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_ranges() {
        // Exactly at the edges is accepted, one nanosecond past is not.
        for backend in [Backend::Std, Backend::Chrono, Backend::Jiff] {
            let (min, max) = backend.range();
            assert_eq!(parse_for(&format_nanos(max), backend), Ok(max));
            assert!(parse_for(&format_nanos(max + 1), backend).is_err());
            assert_eq!(parse_for(&format_nanos(min), backend), Ok(min));
            assert!(parse_for(&format_nanos(min - 1), backend).is_err());
        }
        assert_eq!(
            parse_for("18446744073709551616s", Backend::Std)
                .unwrap_err()
                .to_string(),
            "invalid duration `18446744073709551616s`: out of range for std::time::Duration"
        );
        assert!(parse_for("-1s", Backend::Std).is_err());
        assert!(parse_for("-1s", Backend::Chrono).is_ok());
    }

    #[test]
    fn parses_units_and_combinations() {
        let s = NANOS_PER_SEC;
        let cases = [
            ("0", 0),
            ("0s", 0),
            ("5s", 5 * s),
            ("250ms", 250_000_000),
            ("10us", 10_000),
            ("10µs", 10_000),
            ("7ns", 7),
            ("2m", 120 * s),
            ("1h30m", 5_400 * s),
            ("1h 30m", 5_400 * s),
            (" 1d ", 86_400 * s),
            ("1s500ms", s + 500_000_000),
            ("-2s", -2 * s),
            ("+2s", 2 * s),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_nanos(input), Ok(expected), "input: {input}");
        }
    }

    #[test]
    fn rejects_malformed() {
        for input in [
            "", " ", "-", "5", "1h30", "s", "5 s x", "5x", "1.5s", "5 sec", "h1",
        ] {
            assert!(parse_nanos(input).is_err(), "input: {input:?}");
        }
        assert_eq!(
            parse_nanos("5").unwrap_err().to_string(),
            "invalid duration `5`: missing unit after `5` (expected one of ns, us, ms, s, m, h, d)"
        );
        assert!(parse_nanos(&format!("{}d", u128::MAX)).is_err());
    }

    #[test]
    fn format_round_trips() {
        for input in ["0s", "5s", "250ms", "1h30m", "1d2h3m4s5ms6us7ns", "-1m1s"] {
            let nanos = parse_nanos(input).unwrap();
            assert_eq!(format_nanos(nanos), input);
            assert_eq!(parse_nanos(&format_nanos(nanos)), Ok(nanos));
        }
        assert_eq!(format_nanos(90 * NANOS_PER_SEC), "1m30s");
    }
}
