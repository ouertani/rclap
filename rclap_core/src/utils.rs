use crate::{
    CHRONO_DURATION, DURATION, JIFF_DURATION, NONZERO_INTS, NONZERO_PREFIX, PATH_BUF, URL,
    nonzero_int,
};

pub(crate) const NATIVE_TYPES: [&str; 20] = [
    "int", "float", "bool", "string", "path", "url", "duration", "char", "i8", "i16", "i32", "i64",
    "u8", "u16", "u32", "u64", "usize", "isize", "f32", "f64",
];
fn is_native_type(ty: &str) -> bool {
    NATIVE_TYPES.contains(&ty.to_lowercase().as_str())
        || ty == PATH_BUF
        || ty == URL
        || [DURATION, CHRONO_DURATION, JIFF_DURATION].contains(&ty)
        || nonzero_int(&to_type(ty)).is_some()
        || ty == "String"
}
fn to_type(ty: &str) -> String {
    let ty_lower = ty.to_lowercase();
    if let Some(int) = ty_lower.strip_prefix("nonzero_") {
        assert!(
            NONZERO_INTS.contains(&int),
            "Invalid type `{ty}`: non-zero types exist for {}",
            NONZERO_INTS.map(|i| format!("nonzero_{i}")).join(", ")
        );
        // `u32` -> `NonZeroU32`, `usize` -> `NonZeroUsize`.
        let mut chars = int.chars();
        let first = chars.next().unwrap().to_ascii_uppercase();
        return format!("{NONZERO_PREFIX}{first}{}", chars.as_str());
    }
    match ty_lower.as_str() {
        "int" => "i64".to_string(),
        "float" => "f64".to_string(),
        "bool" => "bool".to_string(),
        "string" => "String".to_string(),
        "path" => PATH_BUF.to_string(),
        "url" => URL.to_string(),
        "duration" => DURATION.to_string(),
        "char" => "char".to_string(),
        "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "usize" | "isize" | "f32"
        | "f64" => ty_lower,
        _ => ty.to_string(),
    }
}
pub(crate) fn get_field_type(
    table: &toml::map::Map<String, toml::Value>,
    has_sub: bool,
    field_name: &str,
) -> RawField {
    let field_type = table.get("type").and_then(|v| v.as_str()).map(to_type);
    let enum_type = table.get("enum").and_then(|v| v.as_str());
    if let Some(ft) = field_type {
        if ft.starts_with('[') && ft.ends_with(']') {
            let inner_type = &ft[1..ft.len() - 1].trim();
            if is_native_type(inner_type) {
                return RawField {
                    type_name: format!("Vec<{}>", to_type(inner_type)),
                    is_native: true,
                    is_vec: true,
                };
            }
            // TODO:
            panic!("Non-native inner types in Vec are not supported yet");
            // return format!("Vec<{}Config>", to_pascal_case(inner_type));
        }
        return RawField {
            type_name: ft.clone(),
            is_native: is_native_type(&ft),
            is_vec: false,
        };
    }
    if let Some(et) = enum_type {
        let type_name = match parse_vec_enum(et) {
            Some(inner) => format!("Vec<{inner}>"),
            None => et.to_string(),
        };
        return RawField {
            type_name,
            is_native: false,
            is_vec: false,
        };
    }
    if has_sub {
        RawField {
            type_name: format!("{}Config", to_pascal_case(field_name)),
            is_native: false,
            is_vec: false,
        }
    } else {
        RawField {
            type_name: "String".to_string(),
            is_native: true,
            is_vec: false,
        }
    }
}
/// Returns the inner enum name for the vec form `"[Name]"`.
pub(crate) fn parse_vec_enum(enum_type: &str) -> Option<&str> {
    enum_type
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .map(str::trim)
}
#[derive(Clone, Debug)]
pub(crate) struct RawField {
    pub type_name: String,
    pub is_native: bool,
    pub is_vec: bool,
}
/// Converts a TOML key to a `PascalCase` type name: `lag_tracker` -> `LagTracker`.
/// Words are split on `_` and `-`; each word's first char is uppercased, the rest kept as-is.
pub(crate) fn to_pascal_case(s: &str) -> String {
    s.split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
                None => String::new(),
            }
        })
        .collect()
}

/// Keys accepted in a field definition. Any other key must hold a sub-table (a nested field).
pub(crate) const FIELD_KEYS: [&str; 12] = [
    "type",
    "default",
    "doc",
    "env",
    "optional",
    "long",
    "short",
    "secret",
    "enum",
    "variants",
    "case_sensitive",
    "backend",
];

/// Returns the known field key closest to `key`, if it is within a small edit distance.
pub(crate) fn suggest_field_key(key: &str) -> Option<&'static str> {
    FIELD_KEYS
        .iter()
        .map(|known| (levenshtein(key, known), *known))
        .filter(|(distance, _)| *distance <= 2)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, known)| known)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut curr = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            curr.push((prev[j] + cost).min(prev[j + 1] + 1).min(curr[j] + 1));
        }
        prev = curr;
    }
    prev[b.len()]
}
