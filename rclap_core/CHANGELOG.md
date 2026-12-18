# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [4.0.1](https://github.com/ouertani/rclap/compare/rclap_core-v4.0.0...rclap_core-v4.0.1) - 2026-12-18

### Other

- release ([#69](https://github.com/ouertani/rclap/pull/69))

## [4.0.0](https://github.com/ouertani/rclap/compare/rclap_core-v3.5.0...rclap_core-v4.0.0) - 2026-12-17

### Other

- bump versions ([#68](https://github.com/ouertani/rclap/pull/68))

## [3.5.0](https://github.com/ouertani/rclap/compare/rclap_core-v3.4.0...rclap_core-v3.5.0) - 2026-12-17

### Added

- support type = "nonzero_<int>" fields as std::num::NonZero* types ([#66](https://github.com/ouertani/rclap/pull/66))
- support type = "duration" fields with std/chrono/jiff backends ([#64](https://github.com/ouertani/rclap/pull/64))
- preserve TOML field order in generated configs; split rclap_derive into modules ([#58](https://github.com/ouertani/rclap/pull/58))

## [3.4.0](https://github.com/ouertani/rclap/compare/rclap_core-v3.3.0...rclap_core-v3.4.0) - 2026-12-17

### Added

- support type = "url" fields parsed into Url with compile-time-validated defaults ([#56](https://github.com/ouertani/rclap/pull/56))

## [3.3.0](https://github.com/ouertani/rclap/compare/rclap_core-v3.2.0...rclap_core-v3.3.0) - 2026-12-16

### Added

- generate UpperCamelCase enum variants while preserving configured values ([#54](https://github.com/ouertani/rclap/pull/54))

## [3.2.0](https://github.com/ouertani/rclap/compare/rclap_core-v3.1.0...rclap_core-v3.2.0) - 2026-12-14

### Added

- update the struct to be CamelCase in case of _ ([#52](https://github.com/ouertani/rclap/pull/52))

## [3.1.0](https://github.com/ouertani/rclap/compare/rclap_core-v3.0.0...rclap_core-v3.1.0) - 2026-12-11

### Added

- compile-time checks for invalid config keys and value types ([#50](https://github.com/ouertani/rclap/pull/50))

## [3.0.0](https://github.com/ouertani/rclap/compare/rclap_core-v2.0.0...rclap_core-v3.0.0) - 2026-12-11

### Added

- enable enum vec ([#46](https://github.com/ouertani/rclap/pull/46))

## [2.0.0](https://github.com/ouertani/rclap/compare/rclap_core-v1.3.2...rclap_core-v2.0.0) - 2026-12-01

### Added

- support cases on enum ([#41](https://github.com/ouertani/rclap/pull/41))

### Other

- comprehensive lint configuration and code cleanup ([#44](https://github.com/ouertani/rclap/pull/44))

## [1.3.2](https://github.com/ouertani/rclap/compare/rclap_core-v1.3.1...rclap_core-v1.3.2) - 2026-10-16

### Other

- release v1.3.1 ([#36](https://github.com/ouertani/rclap/pull/36))

## [1.3.1](https://github.com/ouertani/rclap/compare/rclap_core-v1.3.0...rclap_core-v1.3.1) - 2026-10-16

### Other

- bump to 1.3.1 for patch release ([#35](https://github.com/ouertani/rclap/pull/35))

## [1.3.0](https://github.com/ouertani/rclap/compare/rclap_core-v1.2.2...rclap_core-v1.3.0) - 2026-10-16

### Added

- adding sized types ([#31](https://github.com/ouertani/rclap/pull/31))
