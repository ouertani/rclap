use std::path::PathBuf;

use clap::ValueEnum;
use rclap::config;
use serial_test::serial;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
enum MyEnum {
    A,
    B,
    C,
}
// Variants are Rust keywords, so referencing them in a default requires raw identifiers.
#[expect(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Keyword {
    r#type,
    r#match,
}
#[config(path="second_config.toml" ,derives=[serde::Serialize, serde::Deserialize])]
struct MySecondConfig;
#[test]
#[serial]
fn test_basic_file() {
    #[config]
    struct MyConfig;

    let config = MyConfig::parse();
    assert_eq!(config.port, 8080);
    assert_eq!(config.ip, "localhost".to_string());
}
#[test]
#[serial]
fn test_basic_file_with_env() {
    unsafe {
        std::env::set_var("PORT", "5432");
        std::env::set_var("IP", "127.0.0.1");
    }
    #[config]
    struct MyConfig;
    let config = MyConfig::parse();
    assert_eq!(config.port, 5432);
    assert_eq!(config.ip, "127.0.0.1".to_string());
    unsafe {
        std::env::remove_var("PORT");
        std::env::remove_var("IP");
    }
}
#[test]
#[serial]
fn test_second_file() {
    #[config]
    struct MyConfig;
    #[config("second_config.toml")]
    struct MySecondConfig;
    let config = MyConfig::parse();
    assert_eq!(config.port, 8080);
    assert_eq!(config.ip, "localhost".to_string());
    let second_config = MySecondConfig::parse();
    assert_eq!(second_config.port, 9080);
    assert_eq!(second_config.id, 2);
}
#[test]
#[serial]
fn test_option() {
    #[config("option.toml")]
    struct MyConfig;

    let config = MyConfig::parse();
    assert_eq!(config.port, 9080);
    assert_eq!(config.op_with_default, Some(2));
    assert_eq!(config.op_without_default, None);
}
#[test]
#[serial]
fn test_multi_types() {
    #[config("multi_types.toml")]
    struct MyConfig;

    let config = MyConfig::parse();
    assert_eq!(config.small_int, 80);
    assert_eq!(config.int, 8000);
    assert_eq!(config.float, 90.8);
    assert!(config.boolean);
    assert_eq!(config.string, "string_value");
    assert_eq!(config.path, PathBuf::from("."));
}
#[test]
#[serial]
fn test_inner_types() {
    #[config("config_with_inner.toml")]
    struct MyConfig;

    let config = MyConfig::parse();
    assert_eq!(config.port, 8080);
    assert_eq!(config.url, "localhost".to_string());
    assert_eq!(config.redis.url, "redis://localhost:6379".to_string());
    assert_eq!(config.redis.pool_size, 10);
}
#[test]
#[serial]
fn test_sized_types() {
    #[config("sized_types.toml")]
    struct MyConfig;

    let config = MyConfig::parse();
    assert_eq!(config.small_i32, -12i32);
    assert_eq!(config.small_u32, 12u32);
    assert_eq!(config.big_i64, -8000i64);
    assert_eq!(config.big_u64, 8000u64);
    assert_eq!(config.tiny_i8, -8i8);
    assert_eq!(config.tiny_u8, 8u8);
    assert_eq!(config.mid_i16, -16i16);
    assert_eq!(config.mid_u16, 16u16);
    assert_eq!(config.small_f32, 1.5f32);
    assert_eq!(config.legacy_int, 8080i64);
    assert_eq!(config.legacy_float, 90.8f64);
    assert_eq!(config.isized, -4isize);
    assert_eq!(config.usized, 4usize);
    assert_eq!(config.vec_i32, vec![1i32, -2, 3]);
    assert_eq!(config.vec_u64, vec![1u64, 2, 3]);
    assert_eq!(config.vec_f32, vec![1.5f32, 2.5]);
}
#[test]
#[serial]
fn test_url_not_provided() {
    #[config("config_not_provided.toml")]
    struct MyConfig;
    let config = MyConfig::try_parse();

    assert!(config.is_err());
    unsafe {
        std::env::set_var("URL", "0.0.0.0");
    }

    let config = MyConfig::try_parse();

    assert!(config.is_ok());
    unsafe {
        std::env::remove_var("URL");
    }
}
#[test]
fn test_enum_case_sensitivity() {
    use clap::Parser;
    #[config(path = "enum_case.toml", export = true)]
    struct MyConfig;

    // Case-sensitive by default: exact variant name works, other casing is rejected.
    let config = MyConfig::try_parse_from(["app", "--sensitive", "Dark"]).unwrap();
    assert_eq!(config.sensitive, Sensitive::Dark);
    assert!(MyConfig::try_parse_from(["app", "--sensitive", "dark"]).is_err());

    // `case_sensitive = false` accepts any casing, for inline and external enums.
    let config =
        MyConfig::try_parse_from(["app", "--insensitive", "DARK", "--external", "B"]).unwrap();
    assert_eq!(config.insensitive, Insensitive::Dark);
    assert_eq!(config.external, MyEnum::B);
    let config = MyConfig::try_parse_from(["app", "--insensitive", "dArK"]).unwrap();
    assert_eq!(config.insensitive, Insensitive::Dark);
}
#[test]
#[serial]
fn test_vec_enum() {
    use clap::Parser;
    #[config(path = "vec_enum.toml", export = true)]
    struct MyConfig;

    // Defaults: array, single string, external enum, optional absent.
    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert_eq!(config.colors, vec![Color::Red, Color::Green]);
    assert_eq!(config.insensitive, vec![Shade::Light]);
    assert_eq!(config.external, vec![MyEnum::A, MyEnum::C]);
    assert_eq!(config.maybe, None);
    let map = config.iter_map();
    assert_eq!(map["colors"], "Red,Green");
    assert_eq!(map["external"], "a,c"); // external enum uses clap's default naming
    assert_eq!(map["maybe"], "");

    // Repeated flags and comma-delimited values; case-insensitivity applies per item.
    let config = MyConfig::try_parse_from([
        "app",
        "--colors",
        "Blue",
        "--colors",
        "Red",
        "--shade",
        "dark,LIGHT",
        "--maybe",
        "High",
    ])
    .unwrap();
    assert_eq!(config.colors, vec![Color::Blue, Color::Red]);
    assert_eq!(config.insensitive, vec![Shade::Dark, Shade::Light]);
    assert_eq!(config.maybe, Some(vec![Level::High]));
    assert_eq!(config.iter_map()["maybe"], "High");

    // Invalid / wrong-case variants are rejected for case-sensitive enums.
    assert!(MyConfig::try_parse_from(["app", "--colors", "Purple"]).is_err());
    assert!(MyConfig::try_parse_from(["app", "--colors", "red"]).is_err());

    // Env var is comma-delimited.
    unsafe {
        std::env::set_var("COLORS", "Green,Blue");
    }
    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert_eq!(config.colors, vec![Color::Green, Color::Blue]);
    unsafe {
        std::env::remove_var("COLORS");
    }
}
#[test]
fn test_external_enum_raw_ident_default() {
    use clap::Parser;
    #[config(path = "raw_enum.toml", export = true)]
    struct MyConfig;

    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert_eq!(config.single, Keyword::r#type);
    assert_eq!(config.many, vec![Keyword::r#match, Keyword::r#type]);
}
#[test]
fn test_section_fields_named_like_settings() {
    use clap::Parser;
    #[config(path = "section_keys.toml", export = true)]
    struct MyConfig;

    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert_eq!(config.database.variants, "primary");
    assert!(config.database.case_sensitive);

    let config = MyConfig::try_parse_from(["app", "--variants", "replica"]).unwrap();
    assert_eq!(config.database.variants, "replica");
}
#[test]
fn test_snake_case_section_type_name() {
    use clap::Parser;
    #[config(path = "snake_section.toml", export = true)]
    struct MyConfig;

    let config = MyConfig::try_parse_from(["app"]).unwrap();
    let tracker: LagTrackerConfig = config.lag_tracker;
    assert_eq!(tracker.interval, 30);
}

#[test]
#[serial]
fn test_snake_case_enum_variants() {
    use clap::Parser;
    #[config(path = "snake_enum.toml", derives = [serde::Serialize, serde::Deserialize])]
    struct MyConfig;

    // Rust variants are UpperCamelCase; defaults use the TOML spelling.
    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert_eq!(config.mode, AuthMode::WorkloadIdentity);
    assert_eq!(config.format, LogFormat::Json);
    assert_eq!(config.units, vec![Unit::Hours, Unit::Weeks]);

    // CLI values keep the snake_case spelling.
    let config =
        MyConfig::try_parse_from(["app", "--mode", "connection_string", "--units", "days"])
            .unwrap();
    assert_eq!(config.mode, AuthMode::ConnectionString);
    assert_eq!(config.units, vec![Unit::Days]);
    assert!(MyConfig::try_parse_from(["app", "--mode", "ConnectionString"]).is_err());

    // Env values too.
    unsafe { std::env::set_var("AUTH_MODE", "cli") };
    let config = MyConfig::try_parse_from(["app"]).unwrap();
    unsafe { std::env::remove_var("AUTH_MODE") };
    assert_eq!(config.mode, AuthMode::Cli);

    // Display, iter_map and serde all use the TOML spelling.
    assert_eq!(AuthMode::WorkloadIdentity.to_string(), "workload_identity");
    let map = config.iter_map();
    assert_eq!(map["mode"], "cli");
    assert_eq!(map["units"], "hours,weeks");
    use serde::Deserialize;
    use serde::de::value::{Error, StrDeserializer};
    let de = StrDeserializer::<Error>::new("workload_identity");
    assert_eq!(
        AuthMode::deserialize(de).unwrap(),
        AuthMode::WorkloadIdentity
    );
}

#[test]
#[serial]
fn test_url_types() {
    use clap::Parser;
    use rclap::Url;
    #[config("url_types.toml")]
    struct MyConfig;

    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert_eq!(
        config.endpoint,
        Url::parse("http://localhost:4317").unwrap()
    );
    assert_eq!(config.endpoint.port(), Some(4317));
    assert_eq!(config.jwks_url, None);
    assert_eq!(
        config.mirrors,
        vec![
            Url::parse("https://a.example.com").unwrap(),
            Url::parse("https://b.example.com/x").unwrap(),
        ]
    );
    assert_eq!(config.schema_registry.url.host_str(), Some("registry"));
    assert!(config.no_mirrors.is_empty());

    // iter_map uses the normalized URL string.
    let map = config.iter_map();
    assert_eq!(map["endpoint"], "http://localhost:4317/");
    assert_eq!(map["jwks_url"], "");
    assert_eq!(
        map["mirrors"],
        "https://a.example.com/,https://b.example.com/x"
    );
    assert_eq!(map["schema_registry.url"], "http://registry:8081/");

    // CLI and env values are parsed into Url.
    let config = MyConfig::try_parse_from([
        "app",
        "--myconfig.jwks_url",
        "https://auth.example.com/.well-known/jwks.json",
    ])
    .unwrap();
    assert_eq!(config.jwks_url.unwrap().path(), "/.well-known/jwks.json");
    unsafe { std::env::set_var("OTLP_ENDPOINT", "https://collector:4318") };
    let config = MyConfig::try_parse_from(["app"]);
    unsafe { std::env::remove_var("OTLP_ENDPOINT") };
    assert_eq!(config.unwrap().endpoint.scheme(), "https");

    // Malformed values fail at parse time instead of at first use.
    let err = MyConfig::try_parse_from(["app", "--myconfig.endpoint", "not a url"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
    unsafe { std::env::set_var("OTLP_ENDPOINT", "   ") };
    let config = MyConfig::try_parse_from(["app"]);
    unsafe { std::env::remove_var("OTLP_ENDPOINT") };
    assert!(config.is_err());
}

#[test]
#[serial]
fn test_vec_defaults() {
    use clap::Parser;
    #[config("vec_defaults.toml")]
    struct MyConfig;

    // Empty array defaults compile and yield empty vecs.
    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert!(config.no_strings.is_empty());
    assert!(config.no_ints.is_empty());
    assert!(config.no_paths.is_empty());
    assert_eq!(
        config.paths,
        vec![PathBuf::from("/tmp"), PathBuf::from("a/b")]
    );

    let map = config.iter_map();
    assert_eq!(map["no_strings"], "");
    assert_eq!(map["no_paths"], "");
    assert_eq!(map["maybe_names"], "");
    assert_eq!(map["paths"], "/tmp,a/b");

    unsafe { std::env::set_var("PATHS", "x,y/z") };
    let config = MyConfig::try_parse_from(["app"]);
    unsafe { std::env::remove_var("PATHS") };
    assert_eq!(
        config.unwrap().paths,
        vec![PathBuf::from("x"), PathBuf::from("y/z")]
    );
}

#[test]
#[serial]
fn test_duration_types() {
    use clap::Parser;
    use rclap::{chrono::TimeDelta, jiff::SignedDuration};
    use std::time::Duration;
    #[config("duration_types.toml")]
    struct MyConfig;

    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert_eq!(config.timeout, Duration::from_secs(5));
    assert_eq!(config.poll, Duration::from_secs(90));
    assert_eq!(config.ttl, TimeDelta::hours(1));
    assert_eq!(config.skew, TimeDelta::milliseconds(-250));
    assert_eq!(config.grace, SignedDuration::from_mins(90));
    assert_eq!(config.idle, None);
    assert_eq!(
        config.backoff,
        vec![
            Duration::from_millis(100),
            Duration::from_secs(1),
            Duration::from_secs(10)
        ]
    );
    assert!(config.windows.is_empty());
    assert_eq!(config.http.read_timeout, TimeDelta::seconds(30));

    // iter_map writes the same syntax the parser reads.
    let map = config.iter_map();
    assert_eq!(map["timeout"], "5s");
    assert_eq!(map["poll"], "1m30s");
    assert_eq!(map["ttl"], "1h");
    assert_eq!(map["skew"], "-250ms");
    assert_eq!(map["grace"], "1h30m");
    assert_eq!(map["idle"], "");
    assert_eq!(map["backoff"], "100ms,1s,10s");
    assert_eq!(map["windows"], "");
    assert_eq!(config.retry_delays, None);
    assert_eq!(map["retry_delays"], "");
    let config = MyConfig::try_parse_from([
        "app",
        "--myconfig.retry_delays",
        "1s",
        "--myconfig.retry_delays",
        "5s",
    ])
    .unwrap();
    assert_eq!(
        config.retry_delays,
        Some(vec![Duration::from_secs(1), Duration::from_secs(5)])
    );
    assert_eq!(config.iter_map()["retry_delays"], "1s,5s");
    let config = MyConfig::try_parse_from(["app"]).unwrap();
    let map = config.iter_map();
    assert_eq!(map["http.read_timeout"], "30s");

    // CLI and env values go through the same parser.
    let config = MyConfig::try_parse_from(["app", "--myconfig.idle", "2h"]).unwrap();
    assert_eq!(config.idle, Some(Duration::from_secs(7200)));
    unsafe {
        std::env::set_var("TIMEOUT", "750ms");
        std::env::set_var("BACKOFF", "1s,2s");
    }
    let config = MyConfig::try_parse_from(["app"]);
    unsafe {
        std::env::remove_var("TIMEOUT");
        std::env::remove_var("BACKOFF");
    }
    let config = config.unwrap();
    assert_eq!(config.timeout, Duration::from_millis(750));
    assert_eq!(
        config.backoff,
        vec![Duration::from_secs(1), Duration::from_secs(2)]
    );

    // Malformed values fail at parse time with the parser's message.
    // (`--flag=value` so a leading `-` is read as a value, not a flag.)
    for bad in ["5", "5x", "1.5s", "-1s"] {
        let arg = format!("--myconfig.timeout={bad}");
        let err = MyConfig::try_parse_from(["app", arg.as_str()]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation, "{bad}");
    }
    let err = MyConfig::try_parse_from(["app", "--myconfig.timeout", "5"]).unwrap_err();
    assert!(err.to_string().contains("missing unit after `5`"), "{err}");
    // Negative values are fine for signed backends.
    let config = MyConfig::try_parse_from(["app", "--myconfig.ttl=-1m"]).unwrap();
    assert_eq!(config.ttl, TimeDelta::minutes(-1));
}

#[test]
fn test_duration_types_serde() {
    // Every duration backend (and url) must implement the serde derives when rclap's `serde`
    // feature is on, so a config containing them can derive Serialize/Deserialize.
    fn assert_serde<T: serde::Serialize + for<'de> serde::Deserialize<'de>>() {}
    #[config(
        path = "duration_types.toml",
        derives = [serde::Serialize, serde::Deserialize]
    )]
    struct MyConfig;
    #[config(path = "url_types.toml", derives = [serde::Serialize, serde::Deserialize])]
    struct UrlConfig;

    assert_serde::<MyConfig>();
    assert_serde::<UrlConfig>();
}

#[test]
#[serial]
fn test_nonzero_types() {
    use clap::Parser;
    use std::num::{NonZeroI32, NonZeroU8, NonZeroU16, NonZeroU32, NonZeroUsize};
    #[config("nonzero_types.toml")]
    struct MyConfig;

    let config = MyConfig::try_parse_from(["app"]).unwrap();
    assert_eq!(config.workers, NonZeroUsize::new(4).unwrap());
    assert_eq!(config.offset, NonZeroI32::new(-1).unwrap());
    assert_eq!(config.retries, None);
    assert_eq!(
        config.shards,
        [1, 2, 4].map(|n| NonZeroU16::new(n).unwrap()).to_vec()
    );
    assert_eq!(config.redis.pool_size, NonZeroU32::new(8).unwrap());
    assert_eq!(
        config.ids.iter().map(|n| n.get()).collect::<Vec<_>>(),
        [u64::MAX, 7]
    );
    assert_eq!(config.lag_tracker.size, NonZeroUsize::new(1024).unwrap());
    assert_eq!(config.graphql.page_size, NonZeroU16::new(100).unwrap());
    // The value is still easy to use as a plain integer.
    assert_eq!(config.redis.pool_size.get(), 8u32);

    let map = config.iter_map();
    assert_eq!(map["workers"], "4");
    assert_eq!(map["offset"], "-1");
    assert_eq!(map["retries"], "");
    assert_eq!(map["shards"], "1,2,4");
    assert_eq!(map["redis.pool_size"], "8");

    let config = MyConfig::try_parse_from(["app", "--myconfig.retries", "3"]).unwrap();
    assert_eq!(config.retries, NonZeroU8::new(3));

    // 0 is rejected wherever it comes from: CLI, env, list elements.
    for args in [
        ["app", "--myconfig.workers", "0"],
        ["app", "--myconfig.retries", "0"],
        ["app", "--myconfig.shards", "0"],
        ["app", "--myconfig.retries", "256"],
    ] {
        let err = MyConfig::try_parse_from(args).unwrap_err();
        assert_eq!(
            err.kind(),
            clap::error::ErrorKind::ValueValidation,
            "{args:?}"
        );
    }
    unsafe { std::env::set_var("REDIS_POOL_SIZE", "0") };
    let err = MyConfig::try_parse_from(["app"]);
    unsafe { std::env::remove_var("REDIS_POOL_SIZE") };
    let err = err.unwrap_err();
    assert!(err.to_string().contains("zero"), "{err}");
}
