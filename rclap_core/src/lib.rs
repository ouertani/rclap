pub mod ast;
pub mod duration;
pub use ast::{EnumField, ExternalStruct, Field, GenericSpec, Spec, SubField};
mod utils;
use std::{collections::HashMap, path::PathBuf};

use crate::{
    ast::VecField,
    utils::{FIELD_KEYS, get_field_type, parse_vec_enum, suggest_field_key},
};

use serde::Deserialize;

pub const PATH_BUF: &str = "std::path::PathBuf";
/// `type = "url"` maps to the `url::Url` re-exported by the `rclap` facade crate.
pub const URL: &str = "rclap::Url";
/// `type = "duration"` (default `backend = "std"`).
pub const DURATION: &str = "std::time::Duration";
/// `type = "duration", backend = "chrono"`, via the `chrono` re-exported by `rclap`.
pub const CHRONO_DURATION: &str = "rclap::chrono::TimeDelta";
/// `type = "duration", backend = "jiff"`, via the `jiff` re-exported by `rclap`.
pub const JIFF_DURATION: &str = "rclap::jiff::SignedDuration";
/// Prefix of the `std::num::NonZero*` types generated for `type = "nonzero_<int>"`.
pub const NONZERO_PREFIX: &str = "std::num::NonZero";
/// Integer types with a `nonzero_<int>` form (`nonzero_u32` -> `std::num::NonZeroU32`).
pub const NONZERO_INTS: [&str; 10] = [
    "i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "u64", "usize",
];

/// The integer behind a non-zero type: `"u32"` for `std::num::NonZeroU32` or
/// `Vec<std::num::NonZeroU32>`, `None` for any other type.
#[must_use]
pub fn nonzero_int(type_name: &str) -> Option<&'static str> {
    let elem = type_name
        .strip_prefix("Vec<")
        .and_then(|t| t.strip_suffix('>'))
        .unwrap_or(type_name);
    let int = elem.strip_prefix(NONZERO_PREFIX)?.to_lowercase();
    NONZERO_INTS.into_iter().find(|i| *i == int)
}
#[derive(serde::Deserialize, Debug)]
pub struct ConfigSpec {
    pub fields: Vec<Spec>,
}
impl ConfigSpec {
    pub fn from_file(
        path: &PathBuf,
        struct_name: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        if path.extension().and_then(|s| s.to_str()) == Some("toml") {
            let spec = Self::load_toml_config(&content, struct_name);
            Ok(spec)
        } else {
            Err("Unsupported file format. Only .toml is supported.".into())
        }
    }
    fn load_toml_config(toml_content: &str, struct_name: &str) -> Self {
        let generic_config_spec: GenericConfigSpec = toml::from_str(toml_content)
            .unwrap_or_else(|e| panic!("Failed to parse TOML config: {e}"));
        generic_config_spec
            .with_struct_name(struct_name.to_string())
            .into()
    }
}

#[derive(Debug, Deserialize)]
pub struct GenericConfigSpec {
    /// Field tables in file order (`toml` is built with `preserve_order`), so the generated
    /// struct, `--help` and serde field order follow the TOML file and are reproducible.
    #[serde(flatten)]
    pub fields: toml::Table,
    struct_name: Option<String>,
}
impl GenericConfigSpec {
    #[must_use]
    pub fn with_struct_name(self, struct_name: String) -> Self {
        Self {
            fields: self.fields,
            struct_name: Some(struct_name),
        }
    }
}
impl From<GenericConfigSpec> for ConfigSpec {
    fn from(generic: GenericConfigSpec) -> Self {
        let mut fields = Vec::new();
        let struct_name = generic.struct_name.unwrap_or_else(|| "Config".to_string());
        for (field_name, value) in generic.fields {
            match value {
                toml::Value::Table(table) => {
                    let field_spec = table_to_field_spec(field_name, &table, None, &struct_name);

                    fields.push(field_spec);
                }
                other => panic!(
                    "Invalid field `{field_name}`: expected a table such as \
                     `{field_name} = {{ type = \"...\", default = \"...\" }}`, found {} `{other}`",
                    other.type_str()
                ),
            }
        }

        Self { fields }
    }
}
fn table_to_field_spec(
    toml_tag_name: String,
    table: &toml::value::Table,
    parent_id: Option<String>,
    struct_name: &str,
) -> Spec {
    let name = &toml_tag_name;
    let id = match parent_id {
        None => format!("{struct_name}.{name}"),
        Some(pname) => format!("{pname}.{name}"),
    };
    // No setting takes a table value, so a table is always a child field, even when its name
    // matches a setting (e.g. a field called `variants` inside a `[section]`). Split them up
    // first so the typed setting readers below only ever see non-table values.
    let mut settings = toml::value::Table::new();
    let mut subtype_fields = Vec::new();
    for (key, value) in table {
        if let toml::Value::Table(sub_table) = value {
            let sub_field =
                table_to_field_spec(key.clone(), sub_table, Some(id.clone()), struct_name);
            subtype_fields.push(sub_field);
        } else if FIELD_KEYS.contains(&key.as_str()) {
            settings.insert(key.clone(), value.clone());
        } else {
            let hint =
                suggest_field_key(key).map_or_default(|known| format!(" Did you mean `{known}`?"));
            panic!(
                "Unknown key `{key}` in field `{id}`.{hint} Valid keys: {}",
                FIELD_KEYS.join(", ")
            );
        }
    }
    let table = &settings;

    let doc = get_str(table, "doc", &id);
    let enum_name = get_str(table, "enum", &id);
    // Validated here so `get_field_type` can rely on `type` being a string.
    get_str(table, "type", &id);
    let enum_values = get_str_array(table, "variants", &id).unwrap_or_default();
    let env = get_str(table, "env", &id);
    let long_arg = get_str(table, "long", &id);
    let short_arg = get_str(table, "short", &id).map(|s| {
        let mut chars = s.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => c,
            _ => panic!(
                "Invalid `short` in field `{id}`: expected a single character, found `\"{s}\"`"
            ),
        }
    });
    let mut field_type = get_field_type(table, !subtype_fields.is_empty(), name);
    if let Some(backend) = get_str(table, "backend", &id) {
        field_type.type_name = apply_duration_backend(&field_type.type_name, &backend, &id);
    }
    let optional = get_bool(table, "optional", &id).unwrap_or(false);
    let is_secret = get_bool(table, "secret", &id).unwrap_or(false);
    let case_sensitive = get_bool(table, "case_sensitive", &id).unwrap_or(true);
    // Only single-value fields can be wrapped in `Secret`; anywhere else the setting would be
    // dropped and the value shown in clear (Debug, iter_map), so refuse it.
    let reject_secret = |kind: &str| {
        assert!(
            !is_secret,
            "Invalid `secret` in field `{id}`: `secret = true` is not supported on {kind}"
        );
    };
    if field_type.is_vec {
        reject_secret("array fields");
        let default = table.get("default").cloned();
        if let Some(other) = default.as_ref().filter(|v| !v.is_array()) {
            panic!(
                "Invalid `default` in field `{id}`: expected an array (e.g. `default = [...]`), found {} `{other}`",
                other.type_str()
            );
        }
        let variant = GenericSpec::VecSpec(VecField {
            default,
            env,
            long_arg,
            short_arg,
            optional,
        });
        return Spec::new(toml_tag_name, id, field_type.type_name, doc, variant);
    }
    let is_vec_enum = enum_name
        .as_deref()
        .is_some_and(|e| parse_vec_enum(e).is_some());
    // Vec enums accept an array default (handled below); everything else takes a string.
    let default = if is_vec_enum && table.get("default").is_some_and(toml::Value::is_array) {
        None
    } else {
        get_str(table, "default", &id)
    };
    let variant = if subtype_fields.is_empty() && field_type.is_native {
        GenericSpec::FieldSpec(Field {
            default,
            env,
            long_arg,
            short_arg,
            optional,
            is_secret,
        })
    } else if !subtype_fields.is_empty() {
        reject_secret("sections");
        GenericSpec::SubtypeSpec(SubField(subtype_fields.clone()))
    } else {
        match enum_name {
            Some(enum_name) => {
                reject_secret("enum fields");
                let (enum_name, is_vec) = match parse_vec_enum(&enum_name) {
                    Some(inner) => (inner.to_string(), true),
                    None => (enum_name, false),
                };
                // Vec enums accept an array default, or a single string as a one-element list.
                let (default, vec_default) = if is_vec {
                    // A string default was already read into `default` above.
                    let vec_default = table
                        .get("default")
                        .is_some_and(toml::Value::is_array)
                        .then(|| get_str_array(table, "default", &id))
                        .flatten();

                    (None, vec_default.or_else(|| default.map(|d| vec![d])))
                } else {
                    (default, None)
                };
                let enum_field = EnumField {
                    env,
                    long_arg,
                    short_arg,
                    optional,
                    enum_name,
                    variants: enum_values,
                    default,
                    case_sensitive,
                    is_vec,
                    vec_default,
                };
                validate_enum_variants(&enum_field, &id);
                GenericSpec::EnumSpec(enum_field)
            }
            None => {
                reject_secret("external struct fields");
                GenericSpec::ExternalSpec(ExternalStruct {
                    long_arg,
                    short_arg,
                })
            }
        }
    };

    Spec::new(toml_tag_name, id, field_type.type_name, doc, variant)
}

/// Inline enums: variants must map to distinct Rust identifiers and defaults must name a variant.
/// Resolves `backend = "std" | "chrono" | "jiff"` on a `duration` / `[duration]` field.
fn apply_duration_backend(type_name: &str, backend: &str, id: &str) -> String {
    let target = match backend {
        "std" => DURATION,
        "chrono" => CHRONO_DURATION,
        "jiff" => JIFF_DURATION,
        other => panic!(
            "Invalid `backend` in field `{id}`: expected one of std, chrono, jiff, found `\"{other}\"`"
        ),
    };
    if type_name == DURATION {
        target.to_string()
    } else if type_name == format!("Vec<{DURATION}>") {
        format!("Vec<{target}>")
    } else {
        panic!(
            "Invalid `backend` in field `{id}`: `backend` only applies to `type = \"duration\"` or `type = \"[duration]\"`"
        )
    }
}

fn validate_enum_variants(e: &EnumField, id: &str) {
    if e.variants.is_empty() {
        return;
    }
    let mut seen: HashMap<String, &str> = HashMap::new();
    for v in &e.variants {
        let ident = EnumField::variant_ident(v);
        assert!(
            !ident.is_empty(),
            "Invalid enum variant `\"{v}\"` in field `{id}`: no identifier characters"
        );
        if let Some(prev) = seen.insert(ident.clone(), v) {
            panic!(
                "Invalid `variants` in field `{id}`: `\"{prev}\"` and `\"{v}\"` both map to the Rust variant `{ident}`"
            );
        }
    }
    let defaults = e.default.iter().chain(e.vec_default.iter().flatten());
    for d in defaults {
        assert!(
            e.default_ident(d).is_some(),
            "Invalid `default` in field `{id}`: `\"{d}\"` is not one of the variants [{}]",
            e.variants.join(", ")
        );
    }
}

/// Reads an optional string key, failing if it is present with another TOML type.
fn get_str(table: &toml::value::Table, key: &str, id: &str) -> Option<String> {
    table.get(key).map(|v| match v {
        toml::Value::String(s) => s.clone(),
        other => panic!(
            "Invalid `{key}` in field `{id}`: expected a string (e.g. `{key} = \"{other}\"`), found {} `{other}`",
            other.type_str()
        ),
    })
}

/// Reads an optional boolean key, failing if it is present with another TOML type.
fn get_bool(table: &toml::value::Table, key: &str, id: &str) -> Option<bool> {
    table.get(key).map(|v| match v {
        toml::Value::Boolean(b) => *b,
        other => panic!(
            "Invalid `{key}` in field `{id}`: expected `true` or `false`, found {} `{other}`",
            other.type_str()
        ),
    })
}

/// Reads an optional array-of-strings key, failing on any other shape.
fn get_str_array(table: &toml::value::Table, key: &str, id: &str) -> Option<Vec<String>> {
    let invalid = |other: &toml::Value| -> ! {
        panic!(
            "Invalid `{key}` in field `{id}`: expected an array of strings (e.g. `{key} = [\"A\", \"B\"]`), found {} `{other}`",
            other.type_str()
        )
    };
    table.get(key).map(|v| match v {
        toml::Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().map_or_else(|| invalid(item), String::from))
            .collect(),
        other => invalid(other),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::GenericSpec;
    use crate::utils::to_pascal_case;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::TempDir;
    use toml::map::Map;

    fn get_field<'a>(fields: &'a [Spec], name: &str) -> Option<&'a Spec> {
        fields.iter().find(|f| f.name == name)
    }
    impl ConfigSpec {
        fn get_field(&self, name: &str) -> Option<&Spec> {
            self.fields.iter().find(|f| f.name == name)
        }
    }
    impl Spec {
        fn as_field_spec(&self) -> &Field {
            if let GenericSpec::FieldSpec(f) = &self.variant {
                f
            } else {
                panic!("Not a FieldSpec variant");
            }
        }
        fn as_subtype_spec(&self) -> &SubField {
            if let GenericSpec::SubtypeSpec(s) = &self.variant {
                s
            } else {
                panic!("Not a SubtypeSpec variant");
            }
        }
    }

    // Helper function to create a temporary TOML file
    fn create_temp_toml(content: &str) -> (TempDir, PathBuf) {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test_config.toml");
        fs::write(&file_path, content).unwrap();
        (temp_dir, file_path)
    }

    #[test]
    fn test_simple_field_parsing() {
        let toml_content = r#"
        port = { type = "int", default = "8080", doc = "Server port", env = "PORT" }
        name = { type = "String", default = "test", long = "name", short = "n" }
        "#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");

        assert_eq!(config_spec.fields.len(), 2);

        let port_field = config_spec.get_field("port").unwrap();

        assert_eq!(port_field.name, "port");
        assert_eq!(port_field.field_type, "i64");
        assert_eq!(port_field.doc, Some("Server port".to_string()));
        assert_eq!(port_field.id, ".port");
        let port = port_field.as_field_spec();

        assert_eq!(port.default, Some("8080".to_string()));
        assert_eq!(port.env, Some("PORT".to_string()));
        assert_eq!(port.long_arg, None);
        assert_eq!(port.short_arg, None);

        let name_field = config_spec.get_field("name").unwrap();

        assert_eq!(name_field.name, "name");
        assert_eq!(name_field.field_type, "String");

        let name = name_field.as_field_spec();

        assert_eq!(name.default, Some("test".to_string()));
        assert_eq!(name.env, None);
        assert_eq!(name.long_arg, Some("name".to_string()));
        assert_eq!(name.short_arg, Some('n'));
    }

    #[test]
    fn test_nested_field_parsing() {
        let toml_content = r#"
        [database]
        type = "DatabaseConfig"
        doc = "Database configuration"

        [database.host]
        default = "localhost"
        env = "DB_HOST"
        
        [database.port]
        type = "int"
        default = "5432"
        env = "DB_PORT"
        "#;

        let config_spec = ConfigSpec::load_toml_config(toml_content, "");
        assert_eq!(config_spec.fields.len(), 1);

        // Test database field
        let db_field = &config_spec.fields[0];
        assert_eq!(db_field.name, "database");
        assert_eq!(db_field.field_type, "DatabaseConfig");
        assert_eq!(db_field.id, ".database");

        // Extract and test database subtype

        let fields = db_field.as_subtype_spec();
        assert_eq!(fields.len(), 2);

        // Test host field
        let host_field = &fields[0];
        assert_eq!(host_field.name, "host");
        assert_eq!(host_field.field_type, "String");
        assert_eq!(host_field.id, ".database.host");

        let host = host_field.as_field_spec();

        assert_eq!(host.default, Some("localhost".to_string()));
        assert_eq!(host.env, Some("DB_HOST".to_string()));
        assert_eq!(host.long_arg, None);
        assert_eq!(host.short_arg, None);

        // Test port field
        let port_field = &fields[1];
        assert_eq!(port_field.name, "port");
        assert_eq!(port_field.field_type, "i64");
        assert_eq!(port_field.id, ".database.port");

        let port = port_field.as_field_spec();
        assert_eq!(port.default, Some("5432".to_string()));
        assert_eq!(port.env, Some("DB_PORT".to_string()));
        assert_eq!(port.long_arg, None);
        assert_eq!(port.short_arg, None);
    }

    #[test]
    fn test_deep_nested_structure() {
        let toml_content = r#"
        [app]
        type = "AppConfig"

        [app.server]
        type = "ServerConfig"
        
            [app.server.http]
            type = "HttpConfig"
            port = { type = "int", default = "8080" }
            host = {  default = "localhost" }
            
            [app.server.tls]
            type = "TlsConfig"
            cert = {  env = "TLS_CERT" }
        "#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");

        assert_eq!(config_spec.fields.len(), 1);

        let app_field = config_spec.get_field("app").unwrap();
        assert_eq!(app_field.name, "app");
        assert_eq!(app_field.field_type, "AppConfig");

        let fields = app_field.as_subtype_spec();
        let server_field = get_field(fields, "server").unwrap();
        assert_eq!(server_field.name, "server");
        assert_eq!(server_field.field_type, "ServerConfig");
        assert_eq!(server_field.id, ".app.server");

        let fields = server_field.as_subtype_spec();
        assert_eq!(fields.len(), 2);

        let http_field = &fields[0];
        assert_eq!(http_field.name, "http");
        assert_eq!(http_field.field_type, "HttpConfig");
        assert_eq!(http_field.id, ".app.server.http");

        let fields = http_field.as_subtype_spec();
        assert_eq!(fields.len(), 2);

        let port_field = get_field(fields, "port").unwrap();
        assert_eq!(port_field.name, "port");
        assert_eq!(port_field.id, ".app.server.http.port");
    }

    #[test]
    fn test_optional_fields() {
        let toml_content = r#"
        port = { type = "int", default = "8080", optional = true }
        host = { type = "String", env = "HOST" }
        debug = { type = "bool", optional = false }
        "#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");

        assert_eq!(config_spec.fields.len(), 3);

        let port_field = config_spec.get_field("port").unwrap().as_field_spec();
        assert!(port_field.optional);

        let host_field = config_spec.get_field("host").unwrap().as_field_spec();
        assert!(!host_field.optional); // Not specified

        let debug_field = config_spec.get_field("debug").unwrap().as_field_spec();
        assert!(!debug_field.optional);
    }

    #[test]
    fn test_short_arg_validation() {
        let toml_content = r#"
port = { type = "int", short = "p" }
host = { type = "String", short = "h" }
"#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");

        assert_eq!(config_spec.fields.len(), 2);
        let port = config_spec.get_field("port").unwrap().as_field_spec();
        assert_eq!(port.short_arg, Some('p'));
        let host = config_spec.get_field("host").unwrap().as_field_spec();
        assert_eq!(host.short_arg, Some('h'));
    }

    #[test]
    #[should_panic(expected = "Invalid `short` in field `.port`: expected a single character")]
    fn test_short_arg_multi_char() {
        ConfigSpec::load_toml_config(r#"port = { type = "int", short = "port" }"#, "");
    }

    #[test]
    #[should_panic(expected = "Invalid `short` in field `.port`: expected a single character")]
    fn test_short_arg_empty() {
        ConfigSpec::load_toml_config(r#"port = { type = "int", short = "" }"#, "");
    }

    #[test]
    #[should_panic(expected = "Invalid field `port`: expected a table")]
    fn test_top_level_non_table() {
        ConfigSpec::load_toml_config("port = 8080", "");
    }

    #[test]
    #[should_panic(
        expected = "Invalid `default` in field `.port`: expected a string (e.g. `default = \"8080\"`), found integer `8080`"
    )]
    fn test_default_not_a_string() {
        ConfigSpec::load_toml_config(r#"port = { type = "int", default = 8080 }"#, "");
    }

    #[test]
    #[should_panic(expected = "Invalid `optional` in field `.port`: expected `true` or `false`")]
    fn test_bool_key_wrong_type() {
        ConfigSpec::load_toml_config(r#"port = { type = "int", optional = "true" }"#, "");
    }

    #[test]
    #[should_panic(expected = "Invalid `type` in field `.port`: expected a string")]
    fn test_type_wrong_type() {
        ConfigSpec::load_toml_config(r#"port = { type = 1 }"#, "");
    }

    #[test]
    #[should_panic(expected = "Invalid `variants` in field `.mode`: expected an array of strings")]
    fn test_variants_not_strings() {
        ConfigSpec::load_toml_config(r#"mode = { enum = "Mode", variants = ["A", 1] }"#, "");
    }

    #[test]
    #[should_panic(expected = "Invalid `default` in field `.ids`: expected an array")]
    fn test_vec_default_not_array() {
        ConfigSpec::load_toml_config(r#"ids = { type = "[int]", default = "1" }"#, "");
    }

    #[test]
    #[should_panic(expected = "Invalid `default` in field `.colors`: expected an array of strings")]
    fn test_vec_enum_default_not_strings() {
        ConfigSpec::load_toml_config(
            r#"colors = { enum = "[Color]", variants = ["Red"], default = [1] }"#,
            "",
        );
    }

    #[test]
    fn test_enum_case_sensitive() {
        let toml_content = r#"
default_case = { enum = "A", variants = ["X", "Y"] }
sensitive = { enum = "B", variants = ["X", "Y"], case_sensitive = true }
insensitive = { enum = "C", variants = ["X", "Y"], case_sensitive = false }
external = { enum = "crate::D", case_sensitive = false }
"#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");
        let case_sensitive = |name: &str| match &config_spec.get_field(name).unwrap().variant {
            GenericSpec::EnumSpec(e) => e.case_sensitive,
            _ => panic!("Not an EnumSpec variant"),
        };
        assert!(case_sensitive("default_case"));
        assert!(case_sensitive("sensitive"));
        assert!(!case_sensitive("insensitive"));
        assert!(!case_sensitive("external"));
    }

    #[test]
    fn test_vec_enum() {
        let toml_content = r#"
colors = { enum = "[Color]", variants = ["Red", "Green"], default = ["Red", "Green"] }
single = { enum = "[Color]", default = "Red" }
external = { enum = "[ crate::D ]" }
scalar = { enum = "Color", variants = ["Red"], default = "Red" }
"#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");
        let enum_of = |name: &str| match &config_spec.get_field(name).unwrap().variant {
            GenericSpec::EnumSpec(e) => e.clone(),
            _ => panic!("Not an EnumSpec variant"),
        };

        let colors = config_spec.get_field("colors").unwrap();
        assert_eq!(colors.field_type, "Vec<Color>");
        let e = enum_of("colors");
        assert!(e.is_vec);
        assert_eq!(e.enum_name, "Color");
        assert_eq!(e.variants, vec!["Red", "Green"]);
        assert_eq!(e.default, None);
        assert_eq!(
            e.vec_default,
            Some(vec!["Red".to_string(), "Green".to_string()])
        );

        assert_eq!(enum_of("single").vec_default, Some(vec!["Red".to_string()]));

        let external = config_spec.get_field("external").unwrap();
        assert_eq!(external.field_type, "Vec<crate::D>");
        assert_eq!(enum_of("external").enum_name, "crate::D");
        assert_eq!(enum_of("external").vec_default, None);

        let scalar = enum_of("scalar");
        assert!(!scalar.is_vec);
        assert_eq!(scalar.default, Some("Red".to_string()));
        assert_eq!(scalar.vec_default, None);
    }

    #[test]
    fn test_from_file_toml() {
        let toml_content = r#"
port = { type = "u16", default = "8080" }
host = { type = "String", default = "localhost" }
"#;
        let (_temp_dir, file_path) = create_temp_toml(toml_content);

        let config_spec = ConfigSpec::from_file(&file_path, "").unwrap();
        assert_eq!(config_spec.fields.len(), 2);
    }

    #[test]
    fn test_from_file_unsupported_format() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("config.yaml");
        fs::write(&file_path, "port: 8080").unwrap();

        let result = ConfigSpec::from_file(&file_path, "");
        assert!(result.is_err());
        match result {
            Err(e) => assert!(e.to_string().contains("Unsupported file format")),
            Ok(_) => panic!("Expected an error"),
        }
    }

    #[test]
    fn test_from_file_nonexistent() {
        let file_path = PathBuf::from("nonexistent.toml");
        let result = ConfigSpec::from_file(&file_path, "");
        assert!(result.is_err());
    }

    #[test]
    fn test_enum_variant_idents() {
        let config_spec = ConfigSpec::load_toml_config(
            r#"
mode = { enum = "Mode", variants = ["connection_string", "cli"], default = "CLI", case_sensitive = false }
ext = { enum = "crate::Keyword", default = "r#type" }
"#,
            "",
        );
        let GenericSpec::EnumSpec(e) = &config_spec.get_field("mode").unwrap().variant else {
            panic!("expected enum");
        };
        assert_eq!(
            EnumField::variant_ident("connection_string"),
            "ConnectionString"
        );
        assert_eq!(EnumField::variant_ident("SignAndEncrypt"), "SignAndEncrypt");
        assert_eq!(e.default_ident("CLI").as_deref(), Some("Cli"));
        assert_eq!(e.default_ident("nope"), None);
        let GenericSpec::EnumSpec(ext) = &config_spec.get_field("ext").unwrap().variant else {
            panic!("expected enum");
        };
        assert_eq!(ext.default_ident("r#type").as_deref(), Some("r#type"));
    }

    #[test]
    #[should_panic(
        expected = "Invalid `variants` in field `.mode`: `\"foo_bar\"` and `\"FooBar\"` both map to the Rust variant `FooBar`"
    )]
    fn test_enum_variant_ident_collision() {
        ConfigSpec::load_toml_config(
            r#"mode = { enum = "Mode", variants = ["foo_bar", "FooBar"] }"#,
            "",
        );
    }

    #[test]
    #[should_panic(
        expected = "Invalid `default` in field `.mode`: `\"Cli\"` is not one of the variants [cli]"
    )]
    fn test_enum_default_not_a_variant() {
        ConfigSpec::load_toml_config(
            r#"mode = { enum = "Mode", variants = ["cli"], default = "Cli" }"#,
            "",
        );
    }

    #[test]
    fn test_to_pascal_case() {
        assert_eq!(to_pascal_case("hello"), "Hello");
        assert_eq!(to_pascal_case("hello_world"), "HelloWorld");
        assert_eq!(to_pascal_case(""), "");
        assert_eq!(to_pascal_case("a"), "A");
        assert_eq!(to_pascal_case("API"), "API");
        assert_eq!(to_pascal_case("snake_case_name"), "SnakeCaseName");
        assert_eq!(to_pascal_case("lag_tracker"), "LagTracker");
        assert_eq!(to_pascal_case("kebab-case"), "KebabCase");
        assert_eq!(to_pascal_case("_leading__double_"), "LeadingDouble");
    }

    #[test]
    fn test_get_field_type() {
        let mut table = Map::new();

        // Test explicit type
        table.insert(
            "type".to_string(),
            toml::Value::String("CustomType".to_string()),
        );
        assert_eq!(
            get_field_type(&table, false, "test").type_name,
            "CustomType"
        );

        // Test auto-generated type with subfields
        table.clear();
        assert_eq!(
            get_field_type(&table, true, "redis_config").type_name,
            "RedisConfigConfig"
        );

        // Test default string type
        assert_eq!(get_field_type(&table, false, "simple").type_name, "String");
    }

    #[test]
    fn test_sized_int_float_types() {
        let cases = [
            ("int", "i64"),
            ("Int", "i64"),
            ("float", "f64"),
            ("i8", "i8"),
            ("I16", "i16"),
            ("i32", "i32"),
            ("i64", "i64"),
            ("u8", "u8"),
            ("u16", "u16"),
            ("u32", "u32"),
            ("u64", "u64"),
            ("usize", "usize"),
            ("isize", "isize"),
            ("f32", "f32"),
            ("f64", "f64"),
            ("url", "rclap::Url"),
            ("Url", "rclap::Url"),
            ("nonzero_u32", "std::num::NonZeroU32"),
            ("NonZero_usize", "std::num::NonZeroUsize"),
            ("nonzero_i8", "std::num::NonZeroI8"),
            ("nonzero_isize", "std::num::NonZeroIsize"),
        ];
        for (input, expected) in cases {
            let mut table = Map::new();
            table.insert("type".to_string(), toml::Value::String(input.to_string()));
            let field = get_field_type(&table, false, "test");
            assert_eq!(field.type_name, expected, "input: {input}");
            assert!(field.is_native, "input: {input}");
        }

        let vec_cases = [
            ("[i32]", "Vec<i32>"),
            ("[u64]", "Vec<u64>"),
            ("[f32]", "Vec<f32>"),
            ("[int]", "Vec<i64>"),
            ("[float]", "Vec<f64>"),
            ("[url]", "Vec<rclap::Url>"),
            ("[nonzero_u16]", "Vec<std::num::NonZeroU16>"),
        ];
        for (input, expected) in vec_cases {
            let mut table = Map::new();
            table.insert("type".to_string(), toml::Value::String(input.to_string()));
            let field = get_field_type(&table, false, "test");
            assert_eq!(field.type_name, expected, "input: {input}");
            assert!(field.is_vec, "input: {input}");
        }
    }

    #[test]
    fn test_duration_backends() {
        let config_spec = ConfigSpec::load_toml_config(
            r#"
plain = { type = "duration", default = "5s" }
std = { type = "duration", backend = "std" }
chrono = { type = "duration", backend = "chrono" }
jiff = { type = "Duration", backend = "jiff" }
list = { type = "[duration]", backend = "chrono", default = ["1s"] }
"#,
            "",
        );
        let types: Vec<&str> = config_spec
            .fields
            .iter()
            .map(|f| f.field_type.as_str())
            .collect();
        assert_eq!(
            types,
            [
                "std::time::Duration",
                "std::time::Duration",
                "rclap::chrono::TimeDelta",
                "rclap::jiff::SignedDuration",
                "Vec<rclap::chrono::TimeDelta>",
            ]
        );
    }

    #[test]
    #[should_panic(
        expected = "Invalid `backend` in field `.d`: expected one of std, chrono, jiff, found `\"time\"`"
    )]
    fn test_duration_unknown_backend() {
        ConfigSpec::load_toml_config(r#"d = { type = "duration", backend = "time" }"#, "");
    }

    #[test]
    #[should_panic(expected = "Invalid `backend` in field `.port`: `backend` only applies to")]
    fn test_backend_on_non_duration() {
        ConfigSpec::load_toml_config(r#"port = { type = "int", backend = "jiff" }"#, "");
    }

    #[test]
    #[should_panic(
        expected = "Invalid `secret` in field `.v`: `secret = true` is not supported on array fields"
    )]
    fn test_secret_array_rejected() {
        ConfigSpec::load_toml_config(r#"v = { type = "[string]", secret = true }"#, "");
    }

    #[test]
    #[should_panic(
        expected = "Invalid `secret` in field `.v`: `secret = true` is not supported on array fields"
    )]
    fn test_secret_nonzero_array_rejected() {
        ConfigSpec::load_toml_config(
            r#"v = { type = "[nonzero_u16]", default = [1], secret = true }"#,
            "",
        );
    }

    #[test]
    #[should_panic(expected = "`secret = true` is not supported on enum fields")]
    fn test_secret_enum_rejected() {
        ConfigSpec::load_toml_config(
            r#"v = { enum = "Mode", variants = ["a"], secret = true }"#,
            "",
        );
    }

    #[test]
    #[should_panic(expected = "`secret = true` is not supported on sections")]
    fn test_secret_section_rejected() {
        ConfigSpec::load_toml_config("[db]\nsecret = true\nhost = { default = \"h\" }", "");
    }

    #[test]
    fn test_nonzero_int() {
        assert_eq!(nonzero_int("std::num::NonZeroU32"), Some("u32"));
        assert_eq!(nonzero_int("Vec<std::num::NonZeroUsize>"), Some("usize"));
        assert_eq!(nonzero_int("u32"), None);
        assert_eq!(nonzero_int("std::num::NonZeroF32"), None);
    }

    #[test]
    #[should_panic(expected = "Invalid type `nonzero_f32`: non-zero types exist for nonzero_i8")]
    fn test_nonzero_float_rejected() {
        ConfigSpec::load_toml_config(r#"x = { type = "nonzero_f32", default = "1" }"#, "");
    }

    #[test]
    fn test_fields_keep_file_order() {
        // Deliberately not alphabetical, at the top level and inside sections.
        let config_spec = ConfigSpec::load_toml_config(
            r#"
zeta = { type = "int", default = "1" }
alpha = { default = "a" }
mid = { type = "bool", default = "true" }

[server]
port = { type = "u16", default = "80" }
host = { default = "localhost" }
"#,
            "",
        );
        let names: Vec<&str> = config_spec.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["zeta", "alpha", "mid", "server"]);
        let server = config_spec.fields[3].as_subtype_spec();
        let names: Vec<&str> = server.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["port", "host"]);
    }

    #[test]
    #[should_panic(expected = "Unknown key `defualt` in field `.port`. Did you mean `default`?")]
    fn test_unknown_key_with_suggestion() {
        ConfigSpec::load_toml_config(r#"port = { type = "int", defualt = "8080" }"#, "");
    }

    #[test]
    #[should_panic(expected = "Unknown key `color` in field `.port`. Valid keys: type, default")]
    fn test_unknown_key_without_suggestion() {
        ConfigSpec::load_toml_config(r#"port = { type = "int", color = "red" }"#, "");
    }

    #[test]
    #[should_panic(expected = "Unknown key `evn` in field `.database.url`. Did you mean `env`?")]
    fn test_unknown_key_in_section() {
        let toml_content = r#"
[database]
url = { default = "localhost", evn = "DB_URL" }
"#;
        ConfigSpec::load_toml_config(toml_content, "");
    }

    #[test]
    fn test_all_known_keys_accepted() {
        let toml_content = r#"
port = { type = "int", default = "8080", doc = "d", env = "PORT", optional = true, long = "p", short = "p", secret = true }
mode = { enum = "Mode", variants = ["A", "B"], default = "A", case_sensitive = false }
"#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");
        assert_eq!(config_spec.fields.len(), 2);
    }

    #[test]
    fn test_section_children_named_like_settings() {
        // Child tables are fields even when their names collide with setting keys.
        let toml_content = r#"
[database]
doc = "Database settings"
variants = { type = "string", default = "primary" }
case_sensitive = { type = "bool", default = "true" }
default = { type = "int", default = "5" }
env = { default = "prod", env = "DB_ENV" }
"#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");
        let db = config_spec.get_field("database").unwrap();
        assert_eq!(db.doc.as_deref(), Some("Database settings"));
        let fields = db.as_subtype_spec();
        assert_eq!(fields.len(), 4);

        let variants = get_field(fields, "variants").unwrap();
        assert_eq!(variants.field_type, "String");
        assert_eq!(variants.as_field_spec().default.as_deref(), Some("primary"));

        let case_sensitive = get_field(fields, "case_sensitive").unwrap();
        assert_eq!(case_sensitive.field_type, "bool");
        assert_eq!(
            case_sensitive.as_field_spec().default.as_deref(),
            Some("true")
        );

        let default = get_field(fields, "default").unwrap();
        assert_eq!(default.field_type, "i64");
        assert_eq!(default.as_field_spec().default.as_deref(), Some("5"));

        let env = get_field(fields, "env").unwrap();
        assert_eq!(env.as_field_spec().env.as_deref(), Some("DB_ENV"));
    }

    #[test]
    fn test_top_level_fields_named_like_settings() {
        let toml_content = r#"
variants = { type = "string", default = "primary" }
case_sensitive = { type = "bool", default = "false" }
"#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");
        assert_eq!(config_spec.fields.len(), 2);
        assert_eq!(
            config_spec.get_field("variants").unwrap().field_type,
            "String"
        );
        assert_eq!(
            config_spec.get_field("case_sensitive").unwrap().field_type,
            "bool"
        );
    }

    #[test]
    #[should_panic(expected = "Invalid `variants` in field `.mode`: expected an array of strings")]
    fn test_variants_setting_still_validated() {
        // A non-table `variants` is still the enum setting and keeps its type check.
        ConfigSpec::load_toml_config(r#"mode = { enum = "Mode", variants = "A" }"#, "");
    }

    #[test]
    fn test_suggest_field_key() {
        use crate::utils::suggest_field_key;
        assert_eq!(suggest_field_key("defualt"), Some("default"));
        assert_eq!(suggest_field_key("tpye"), Some("type"));
        assert_eq!(suggest_field_key("optinal"), Some("optional"));
        assert_eq!(suggest_field_key("variant"), Some("variants"));
        assert_eq!(suggest_field_key("unrelated"), None);
    }

    #[test]
    #[should_panic(expected = "Failed to parse TOML config")]
    fn test_invalid_toml_parsing() {
        let invalid_toml = r#"
                                            invalid toml content
                                            port = 
                                            "#;
        ConfigSpec::load_toml_config(invalid_toml, "");
    }

    #[test]
    fn test_complex_mixed_structure() {
        let toml_content = r#"
                                            # Simple top-level fields
                                            app_name = { type = "string", default = "MyApp", env = "APP_NAME" }
                                            debug = { type = "bool", default = "false", short = "d" }

                                            # Nested configuration
                                            [database]
                                            type = "DatabaseConfig"
                                            doc = "Database settings"

                                            [database.primary]
                                            type = "ConnectionConfig"
                                            url = { type = "string", env = "DB_PRIMARY_URL", doc = "Primary DB URL" }
                                            pool_size = { type = "int", default = "10" }
                                            
                                            [database.replica]
                                            type = "ConnectionConfig" 
                                            url = { type = "string", env = "DB_REPLICA_URL", optional = true }
                                            pool_size = { type = "int", default = "5" }

                                            # Another top-level section  
                                            [logging]
                                            doc = "Logging configuration"
                                            level = { type = "string", default = "info", env = "LOG_LEVEL", short = "l" }
                                            file = { type = "string", env = "LOG_FILE", optional = true }
                                            "#;
        let config_spec = ConfigSpec::load_toml_config(toml_content, "");

        assert_eq!(config_spec.fields.len(), 4);

        // Check simple fields
        let app_name = config_spec.get_field("app_name").unwrap();
        assert_eq!(app_name.name, "app_name");
        assert_eq!(app_name.field_type, "String");

        let app_name = app_name.as_field_spec();
        assert_eq!(app_name.env, Some("APP_NAME".to_string()));

        // Check nested database config
        let database = config_spec.get_field("database").unwrap();
        assert_eq!(database.name, "database");
        assert_eq!(database.field_type, "DatabaseConfig");

        let fields = database.as_subtype_spec();
        assert_eq!(fields.len(), 2);

        let primary = get_field(fields, "primary").unwrap();
        assert_eq!(primary.name, "primary");
        assert_eq!(primary.id, ".database.primary");

        let primary_subtype = primary.as_subtype_spec();
        let url_field = get_field(primary_subtype, "url").unwrap();
        assert_eq!(url_field.id, ".database.primary.url");

        let logging = config_spec.get_field("logging").unwrap();
        assert_eq!(logging.name, "logging");
        assert_eq!(logging.field_type, "LoggingConfig");

        let logging_subtype = logging.as_subtype_spec();
        let level_field = get_field(logging_subtype, "level").unwrap();
        assert_eq!(level_field.name, "level");
        let level = level_field.as_field_spec();
        assert_eq!(level.short_arg, Some('l'));
    }
}
