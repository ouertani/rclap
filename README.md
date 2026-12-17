# rclap

![Rust](https://img.shields.io/badge/rust-stable-brightgreen.svg)
[![Version](https://img.shields.io/crates/v/rclap.svg)](https://crates.io/crates/rclap)
[![Docs.rs](https://docs.rs/rclap/badge.svg)](https://docs.rs/rclap)
![Advanced](https://img.shields.io/badge/feature-advanced-blue.svg)

> rclap is a Rust utility that helps you create command-line interfaces with the clap crate by reducing boilerplate code. It generates clap structures from a simple TOML configuration file, allowing you to define your application's command-line arguments, environment variables, and default values in one place.

---

## How it works

1- **Create a TOML File**: Define your configuration settings in a simple TOML file, specifying the argument name, type, default value, and associated environment variable.

```toml
# Basic configuration
ip = { default = "localhost", env = "IP" }
port = { type = "int", default = "8080", env = "PORT" }

# Inline enum
style = { enum = "Style", variants = ["Light", "Dark", "System"], default = "Light", env = "STYLE" }

# Array type
colors = { type = "[char]", default = ['R','G','B'], env = "COLORS" }

# Optional values
debug = { type = "bool", optional = true, default = "false", env = "DEBUG" }

# Nested configuration
[database]
url = { default = "localhost:5432", env = "DB_URL" }
pool_size = { type = "int", default = "10", env = "DB_POOL_SIZE" }
```

2- **Apply the Macro**: Use the `#[config]` macro on an empty struct in your Rust code. The macro reads the TOML file and generates the complete clap::Parser implementation for you.

```rust
#[config]
struct MyConfig;
```

3- **Parse and Use**: Your application can then simply call `MyConfig::parse()` to handle all command-line and environment variable parsing.

```rust
fn main() {
    let config = MyConfig::parse();
    println!("Config: {:#?}", config);
    println!("{}", &config.port);
}
```

---

## Advanced Features

### Enum Support

Define enums inline or reference external ones:

```toml
style = { enum = "Style", variants = ["Light", "Dark", "System"], default = "Light", env = "STYLE" }
```

```rust
enum Style {
    Light,
    Dark,
    System,
}
```

Enum values are case-sensitive by default. Set `case_sensitive = false` to accept any casing (e.g. `--style DARK`):

```toml
style = { enum = "Style", variants = ["Light", "Dark", "System"], default = "Light", case_sensitive = false }
```

Variant strings are used verbatim as the accepted CLI / env / serde values, while the generated Rust variants are UpperCamelCase (split on `_` and `-`):

```toml
auth_mode = { enum = "AuthMode", variants = ["connection_string", "workload_identity"], default = "workload_identity", env = "AUTH_MODE", long = "auth_mode" }
```

This generates `AuthMode::ConnectionString` and `AuthMode::WorkloadIdentity`, and accepts `AUTH_MODE=workload_identity` or `--auth_mode connection_string`. `Display` and `iter_map()` print the original string too. Two variants that map to the same Rust name (e.g. `"foo_bar"` and `"FooBar"`), or a `default` that is not one of the `variants`, fail at compile time.

For external enums:

```toml
log_level = { enum = "crate::LogLevel", default = "INFO", env = "LOG_LEVEL" }
```

### Enum Arrays

Wrap the enum name in brackets to get a `Vec` of enum values. This works for inline and external enums:

```toml
colors = { enum = "[Color]", variants = ["Red", "Green", "Blue"], default = ["Red", "Green"], env = "COLORS" }
shades = { enum = "[Shade]", variants = ["Light", "Dark"], default = "Light", case_sensitive = false }
levels = { enum = "[crate::LogLevel]", optional = true }
```

- The generated field is `Vec<Color>`, or `Option<Vec<Color>>` with `optional = true`.
- `default` is an array of variant names; a single string is treated as a one-element list.
- Values can be repeated or comma-separated: `--colors Blue --colors Red` or `--colors Blue,Red`. The env var is comma-separated too (`COLORS=Green,Blue`).
- `case_sensitive = false` applies to each value.
- `iter_map()` joins the values with commas (`"Red,Green"`).

*Example from [vec_enum.toml](./example/vec_enum.toml)*

### Array Types

Use bracket notation for arrays:

```toml
colors = { type = "[char]", default = ['R','G','B'], env = "COLORS" }
digits = { type = "[int]", default = [1,2,3], env = "DIGITS" }
```

### Optional Values

Mark fields as optional with `optional = true`:

```toml
debug = { type = "bool", optional = true, default = "false", env = "DEBUG" }
cache = { type = "string", optional = true, env = "CACHE_DIR" }
```

### Nested Configuration

Create inner configuration structures using section headers. The `[section]` creates a struct:

```toml
app = { type = "AppConfig" }

[database]
url = { default = "localhost:5432", env = "DB_URL" }
pool_size = { type = "int", default = "10", env = "DB_POOL_SIZE" }
```

The `[database]` section generates a `Database` struct.

*Example from [config_with_inner.toml](./example/config_with_inner.toml)*

### iter_map() Method

Convert all configuration to a HashMap for iteration:

```rust
let config = MyConfig::parse();
let map = config.s.iter_map();
for (key, value) in &map {
    println!("{} = {}", key, value);
}
```

Useful for:
- Dynamic config inspection
- Logging all active settings
- Serializing configuration to different formats

*See [main.rs](./example/src/main.rs) for a working example.*

### Custom Derives

Every generated type always derives a fixed set of traits:

| Generated type | Always derived |
|----------------|----------------|
| Config struct and `[section]` structs | `Debug`, `Clone`, `PartialEq`, `clap::Parser` |
| Inline enums (`enum` + `variants`) | `Debug`, `Clone`, `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `clap::ValueEnum` |

Use `derives = [...]` to add more, for example to serialize the configuration with serde:

```rust
#[config(derives = [serde::Serialize, serde::Deserialize])]
struct MyConfig;

// Combined with a custom TOML file:
#[config(path = "second_config.toml", derives = [serde::Serialize, serde::Deserialize])]
struct MySecondConfig;
```

```rust
let config = MyConfig::parse();
let json = serde_json::to_string(&config)?;
```

Things to know:

- **Syntax**: `derives` takes a bracketed, comma-separated list of trait paths (`derives = [A, b::C]`). Use the named form; the shorthand `#[config("file.toml")]` cannot take `derives`.
- **Scope**: the extra derives are added to the config struct **and** to every generated `[section]` struct and inline enum, so each listed trait must be derivable for all of them. For example, `Default` fails on inline enums, and `Hash`/`Eq` fail on structs that contain `f32`/`f64` fields.
- **Field types**: every field type must implement the derived trait too. External types referenced by path (`enum = "crate::MyEnum"`, `type = "crate::MySecondConfig"`) are not generated by rclap, so give them the same derives yourself:

  ```rust
  #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord,
           clap::ValueEnum, serde::Serialize, serde::Deserialize)]
  enum MyEnum { A, B, C }
  ```

- **Dependencies**: the derive macros must be available in your crate (e.g. add `serde = { version = "1.0", features = ["derive"] }` to `Cargo.toml`).

*See [main.rs](./example/src/main.rs) for a working example.*

---

## Example Output

rclap generates clear help messages showing available options, their environment variable names, and default values:

```
Usage: example [OPTIONS]

Options:
      --"ip" <ip>      connection URL [env: IP=] [default: localhost]
      --"port" <port>  Server port number [env: PORT=] [default: 8080]
  -h, --help           Print help
```

---

## Generated Code

The equivalent for the above code will be generated by the macro:

```rust,compile_fail

#[derive(Debug, Clone, PartialEq,  Parser)]
pub struct MyConfig {
    ///Server port number
    #[arg(
        id = "port",
        default_value_t = 8080,
        env = "PORT",
        long = "port"
    )]
    pub port: i64,
    ///connection URL
    #[arg(
        id = "ip",
        default_value = "localhost",
        env = "URL",
        long = "ip"
    )]
    pub ip: String,
}

```

---

## Configuration Settings

| Setting   | Description    |
|-----------|----------------|
| **type**  | Data type: `int` (=`i64`), `float` (=`f64`), `bool`, `string`, `path`, `url` (=`rclap::Url`), `duration` (see below), `char`, `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `usize`, `isize`, `f32`, `f64`, `nonzero_<int>` (e.g. `nonzero_u32` = `std::num::NonZeroU32`, see below), `[T]` for arrays (e.g., `[int]`, `[i32]`, `[char]`, `[url]`, `[duration]`, `[nonzero_u16]`) |
| **env**   | Environment variable name for runtime override |
| **default** | Default value if neither env nor command line argument is set |
| **doc**   | Documentation string displayed in help messages |
| **enum**  | Enum type name: inline (used with `variants`) or external path (e.g. `crate::LogLevel`); `[Name]` for an array of enums |
| **variants** | Array of accepted values for inline enum definitions; Rust variants are their UpperCamelCase form (`workload_identity` → `WorkloadIdentity`) |
| **case_sensitive** | Enum fields only: set to `false` to match values ignoring case (default `true`) |
| **backend** | Duration fields only: `std` (default), `chrono` or `jiff` |
| **optional** | Marks field as optional; value may be absent from config |
| **long**  | Long flag name (same as clap); if not specified, the id value is used |
| **short** | Short flag character (same as clap); must be exactly one character |

The configuration is checked at compile time. A misspelled or unknown key, a value of the wrong type (e.g. `default = 8080` instead of `default = "8080"`, or `optional = "true"` instead of `optional = true`), a multi-character `short`, or a top-level entry that is not a field table fails the build with a message naming the field:

```text
Unknown key `defualt` in field `myconfig.port`. Did you mean `default`? Valid keys: type, default, doc, env, optional, long, short, secret, enum, variants, case_sensitive, backend
```

### URL fields

`type = "url"` parses the value into `rclap::Url` (a re-export of [`url::Url`](https://docs.rs/url)), so a malformed URL from the command line or an environment variable fails at startup with a clap error instead of at first use. The `default` is validated at compile time.

```toml
endpoint = { type = "url", default = "http://localhost:4317", env = "OTLP_ENDPOINT" }
jwks_url = { type = "url", optional = true, env = "JWKS_URL" }
mirrors = { type = "[url]", default = ["https://a.example.com", "https://b.example.com"] }
```

`iter_map()` reports the normalized form (`http://localhost:4317/`). URL fields require the `url` feature (`rclap = { version = "...", features = ["url"] }`); without it, a `type = "url"` field fails the build with a message saying so.

### Duration fields

`type = "duration"` takes human-readable values such as `"5s"`, `"250ms"`, `"1h30m"` or `"1h 30m"` (units `ns`, `us`/`µs`, `ms`, `s`, `m`, `h`, `d`; a bare `"0"` is allowed). `backend` picks the Rust type:

| `backend`       | Rust type                                         | Feature  |
|-----------------|---------------------------------------------------|----------|
| `std` (default) | `std::time::Duration`                             | —        |
| `chrono`        | `chrono::TimeDelta` (as `rclap::chrono::TimeDelta`)     | `chrono` |
| `jiff`          | `jiff::SignedDuration` (as `rclap::jiff::SignedDuration`) | `jiff`   |

```toml
timeout = { type = "duration", default = "5s", env = "TIMEOUT" }
ttl     = { type = "duration", backend = "chrono", default = "1h" }
grace   = { type = "duration", backend = "jiff", default = "-250ms" }
backoff = { type = "[duration]", default = ["100ms", "1s", "10s"] }
```

- All backends accept the same syntax. A malformed value from the command line or the environment fails at startup, and a malformed `default` fails the build.
- `std` durations cannot be negative. `chrono` and `jiff` accept a leading `-`; on the command line pass it as `--flag=-1s`, because clap reads a separate `-1s` as another flag.
- `iter_map()` writes values back in the same syntax (`5s`, `1h30m`), so they can be parsed again. The functions are public in `rclap::duration` (`parse_std`, `format_std`, …).
- Using `backend = "chrono"` or `"jiff"` without the matching feature fails the build with a message naming the feature. `secret = true` is not supported on durations.

### Non-zero integers

`type = "nonzero_<int>"` generates the matching `std::num::NonZero*` type, for `i8`, `i16`, `i32`, `i64`, `isize`, `u8`, `u16`, `u32`, `u64` and `usize`. Use it for sizes and counts where `0` makes no sense (pool sizes, page sizes, buffer lengths):

```toml
pool_size = { type = "nonzero_u32", default = "8", env = "REDIS_POOL_SIZE" }
page_size = { type = "nonzero_u16", default = "100" }
shards    = { type = "[nonzero_u16]", default = [1, 2, 4] }
```

- `0` (or an out-of-range value) from the command line or the environment fails at startup. A zero, out-of-range or non-integer `default` fails the build.
- `nonzero_usize`/`nonzero_isize` defaults are checked against the pointer width of the target being built (e.g. `"4294967296"` fails a 32-bit build), so cross-compiling is covered.
- List defaults may mix integers and strings; use strings above `i64::MAX`, the largest TOML integer (`default = ["18446744073709551615"]`).
- Read the plain integer with `.get()` (`config.pool_size.get()` is a `u32`). `iter_map()` shows the number.
- `secret = true` is not supported on non-zero fields.

---

## Secret Feature

Enable the `secret` feature to access secure wrapper types for passwords, tokens, and API keys. When a field is marked with `secret = true`, its value is hidden in Display and Debug output.

`secret = true` applies to single-value fields only. On an array, enum or section it fails the build instead of being silently ignored, so a value marked secret is never printed in clear.

### Secret Types

**`Secret<S>`** - Generic wrapper for any type implementing `CloneableSecret`:

```rust
use rclap::Secret;

let password: Secret<String> = Secret::new("my_secret_password".to_string());
println!("{}", password); // outputs: *
```

**`StringSecret`** - Specialized wrapper for strings:

```rust
use rclap::StringSecret;

let token = StringSecret::new("my_api_token");
println!("{}", token); // outputs: *
```

### Config Syntax

Mark fields as secrets using the `secret = true` attribute:

```toml
pwd = { default = "changeme", secret = true }
pwd_r = { default = "changeme", optional = true, secret = true }
pwd_int = { default = "123", secret = true, type = "Int" }
```

To access the actual value, use the `expose_secret()` method:

```rust
let config = MyConfig.parse();
println!("{}", config.pwd);          // outputs: *
println!("{}", config.pwd.expose_secret()); // outputs: changeme
```

*Example from [config_with_secret.toml](./example/config_with_secret.toml)*

---

## Example Files

- [config.toml](./example/config.toml)
- [multi_types.toml](./example/multi_types.toml)
- [option.toml](./example/option.toml)
- [second_config.toml](./example/second_config.toml)
- [config_with_inner.toml](./example/config_with_inner.toml)
- [config_with_secret.toml](./example/config_with_secret.toml)
- [enum_case.toml](./example/enum_case.toml)
- [vec_enum.toml](./example/vec_enum.toml)

---

## Dependencies

The rclap utility is a macro generator that relies on two core dependencies:

**clap**: A powerful command-line argument parser for Rust. rclap uses it to parse command-line arguments and generate help messages.

**toml**: A library for parsing and handling TOML files. rclap uses it to read the configuration settings you define in your `.toml` file.

To use rclap, add the following to your `Cargo.toml`:

```toml
clap = { version = "4.5", features = ["env", "derive"] }
```

**Optional features:**

```toml
[dependencies]
# `secrecy`: secret wrapper types; `url`: `type = "url"` fields;
# `chrono` / `jiff`: `type = "duration"` fields with `backend = "chrono"` / `"jiff"`
rclap = { version = "1.0", features = ["secrecy", "url", "chrono", "jiff"] }

[dev-dependencies]
clap = { version = "4.5", features = ["env", "derive"] }
serde = { version = "1.0", features = ["derive"] }   # Required for serialization
```

---

The [example folder](./example) contains more working samples.
