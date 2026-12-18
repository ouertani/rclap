# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.0.1](https://github.com/ouertani/rclap/compare/rclap_derive-v2.0.0...rclap_derive-v2.0.1) - 2026-12-18

### Other

- release ([#69](https://github.com/ouertani/rclap/pull/69))

## [2.0.0](https://github.com/ouertani/rclap/compare/rclap_derive-v1.9.0...rclap_derive-v2.0.0) - 2026-12-17

### Other

- bump versions ([#68](https://github.com/ouertani/rclap/pull/68))

## [1.9.0](https://github.com/ouertani/rclap/compare/rclap_derive-v1.8.0...rclap_derive-v1.9.0) - 2026-12-17

### Added

- support type = "nonzero_<int>" fields as std::num::NonZero* types ([#66](https://github.com/ouertani/rclap/pull/66))
- support type = "duration" fields with std/chrono/jiff backends ([#64](https://github.com/ouertani/rclap/pull/64))
- preserve TOML field order in generated configs; split rclap_derive into modules ([#58](https://github.com/ouertani/rclap/pull/58))

### Other

- *(deps)* bump syn from 2.0.119 to 3.0.10 ([#62](https://github.com/ouertani/rclap/pull/62))
- add cargo-make task flow (lint/fix/tests) with taplo and typos configs ([#65](https://github.com/ouertani/rclap/pull/65))

## [1.8.0](https://github.com/ouertani/rclap/compare/rclap_derive-v1.7.0...rclap_derive-v1.8.0) - 2026-12-17

### Added

- support type = "url" fields parsed into Url with compile-time-validated defaults ([#56](https://github.com/ouertani/rclap/pull/56))

## [1.7.0](https://github.com/ouertani/rclap/compare/rclap_derive-v1.6.1...rclap_derive-v1.7.0) - 2026-12-16

### Added

- generate UpperCamelCase enum variants while preserving configured values ([#54](https://github.com/ouertani/rclap/pull/54))

## [1.6.1](https://github.com/ouertani/rclap/compare/rclap_derive-v1.6.0...rclap_derive-v1.6.1) - 2026-12-14

### Other

- updated the following local packages: rclap_core

## [1.6.0](https://github.com/ouertani/rclap/compare/rclap_derive-v1.5.1...rclap_derive-v1.6.0) - 2026-12-11

### Added

- compile-time checks for invalid config keys and value types ([#50](https://github.com/ouertani/rclap/pull/50))

## [1.5.1](https://github.com/ouertani/rclap/compare/rclap_derive-v1.5.0...rclap_derive-v1.5.1) - 2026-12-11

### Fixed

- support raw-ident enum variants (e.g. `r#type`) in defaults ([#48](https://github.com/ouertani/rclap/pull/48))

## [1.5.0](https://github.com/ouertani/rclap/compare/rclap_derive-v1.4.0...rclap_derive-v1.5.0) - 2026-12-11

### Added

- enable enum vec ([#46](https://github.com/ouertani/rclap/pull/46))

## [1.4.0](https://github.com/ouertani/rclap/compare/rclap_derive-v1.3.3...rclap_derive-v1.4.0) - 2026-12-01

### Added

- support cases on enum ([#41](https://github.com/ouertani/rclap/pull/41))

### Other

- comprehensive lint configuration and code cleanup ([#44](https://github.com/ouertani/rclap/pull/44))

## [1.3.3](https://github.com/ouertani/rclap/compare/rclap_derive-v1.3.2...rclap_derive-v1.3.3) - 2026-10-19

### Other

- upgrade clap version ([#39](https://github.com/ouertani/rclap/pull/39))

## [1.3.2](https://github.com/ouertani/rclap/compare/rclap_derive-v1.3.1...rclap_derive-v1.3.2) - 2026-10-16

### Other

- release v1.3.1 ([#36](https://github.com/ouertani/rclap/pull/36))

## [1.3.1](https://github.com/ouertani/rclap/compare/rclap_derive-v1.3.0...rclap_derive-v1.3.1) - 2026-10-16

### Other

- bump to 1.3.1 for patch release ([#35](https://github.com/ouertani/rclap/pull/35))

## [1.3.0](https://github.com/ouertani/rclap/compare/rclap_derive-v1.2.2...rclap_derive-v1.3.0) - 2026-10-16

### Added

- adding sized types ([#31](https://github.com/ouertani/rclap/pull/31))
