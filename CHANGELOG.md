# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.10.1](https://github.com/NicoZweifel/bevy_feronia/compare/v0.10.0...v0.10.1) - 2026-12-24

### Fixed

- *(examples)* clear the overlay camera every frame ([#121](https://github.com/NicoZweifel/bevy_feronia/pull/121))
- rust deps, renovate min age, make command table ([#113](https://github.com/NicoZweifel/bevy_feronia/pull/113))

### Other

- add snapshots ([#116](https://github.com/NicoZweifel/bevy_feronia/pull/116))
- *(fmt)* add dprint formatting for JSON, TOML, YAML, and Markdown ([#117](https://github.com/NicoZweifel/bevy_feronia/pull/117))
- *(ci)* deny rustdoc and example clippy warnings ([#118](https://github.com/NicoZweifel/bevy_feronia/pull/118))

## [0.10.0](https://github.com/NicoZweifel/bevy_feronia/compare/v0.9.0...v0.10.0) - 2026-12-14

### Added

- [**breaking**] Wind volume ([#107](https://github.com/NicoZweifel/bevy_feronia/pull/107))

### Added

- `WindVolume`: a 3D wind field streamed in 16³ chunks around a `WindFocus` (or the first 3D camera) and filled each frame by a compute pass. Wind-affected materials sample it instead of the noise texture.
- `WindFocusSettings`: how many chunks around the focus are resident. Insert it before `WindSetup` runs.
- `WindCulling`: put on a camera to skip simulating chunks it can't see.

### Changed

- Renamed `GlobalWind` to `GlobalAmbientWind` and `WindTextureSetup` to `WindSetup`.
- `GlobalAmbientWind` holds the ambient wind fields directly (direction, strength, gusts).
- `WindPreset` is replaced by `GlobalAmbientWind::{NONE, MILD, NORMAL, STRONG, STORM}`.
- Per-prefab wind tuning moved from `Wind` to `WindOptions`, which lives on the wind-affected materials instead of `ScatterMaterialOptions`.
- Wind-affected materials no longer carry `current`/`previous` wind or a noise texture; their wind buffers default to the shared volume, so `..default()` is enough.
- Secondary motion (S-curve, bop, twist) scales with the local wind speed.
- The bindless extended material needs `BUFFER_BINDING_ARRAY`; without it, it falls back to non-bindless.

### Removed

- `Wind` (split into `GlobalAmbientWind` fields and `WindOptions`), `GlobalWind::{current, previous, preset}`, `sync_wind_preset` and `cycle_wind_history`.
- `MicroStrength` and per-prefab `micro_strength`; flutter comes from `GlobalAmbientWind::micro_strength`.
- The unused `WindConfig` component.

## [0.9.0](https://github.com/NicoZweifel/bevy_feronia/compare/v0.8.4...v0.9.0) - 2026-12-11

### Added

- Update to bevy 0.20 ([#108](https://github.com/NicoZweifel/bevy_feronia/pull/108))

### Fixed

- fix examples

### Other

- *(ci)* set up release-plz, Renovate, cargo-make, nextest, and split CI jobs
- Merge branch 'dev' of https://github.com/NicoZweifel/bevy_feronia into dev
- Update to bevy 0.19 ([#104](https://github.com/NicoZweifel/bevy_feronia/pull/104))
- `DisablePrepass` component for instanced material ([#105](https://github.com/NicoZweifel/bevy_feronia/pull/105))

## [0.8.3](https://github.com/NicoZweifel/bevy_feronia/compare/v0.8.2...v0.8.3) - 2026-06-03

### Fixed

- fix ci badge
- fix clippy

### Other

- Update EXAMPLES.md ([#101](https://github.com/NicoZweifel/bevy_feronia/pull/101))
- Update handle_scatter_requests.rs
- Update handle_scatter_requests.rs
- save
- Update lib.rs

## [0.8.2](https://github.com/NicoZweifel/bevy_feronia/compare/v0.8.1...v0.8.2) - 2026-02-20

### Added

- lots of fixes / improvements / learnings ([#93](https://github.com/NicoZweifel/bevy_feronia/pull/93))

### Other

- Update example.rs
- Update Cargo.lock
- cleanup cargo toml

## [0.8.1](https://github.com/NicoZweifel/bevy_feronia/compare/v0.8.0...v0.8.1) - 2026-02-07

### Fixed

- versions
- aabb frustum culling (use noAutoAabb)

### Other

- Update Cargo.lock

## [0.5.12](https://github.com/NicoZweifel/bevy_feronia/compare/v0.5.11...v0.5.12) - 2026-01-06

### Other

- *(deps)* bump the dependencies group with 5 updates ([#76](https://github.com/NicoZweifel/bevy_feronia/pull/76))
- Fix CI badge link in README.md
- update contributing (trigger some workflows)
- format
