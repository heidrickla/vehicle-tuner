# Development

| Topic | Rule |
|---|---|
| Language | Rust for the core and CLIs (edition 2024, Rust 1.98 or newer); Kotlin for the Android app |
| Gates | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run`, `cargo deny check`; for `android/`, `./gradlew testDebugUnitTest assembleDebug`. The GitHub workflow runs all of them. |
| Writes | Nothing is written to a vehicle until it is mapped (decision 7). Every line the desktop sends passes the guard in `crates/vt-link/src/guard.rs`, which lets a write through only to the F-150 with the VIN it was granted for, and only where it changes the digits of an open setting. |
| Vehicle data | Reads, factory files and VINs of real vehicles stay in `data/source/` (gitignored). Tests and fixtures use invented VINs. |
| Dependencies | Advisories are fixed by upgrading, never by an ignore entry in `deny.toml`. |
| Commits | Conventional Commits: `type(scope): description`, imperative, lowercase. |
| Line endings | LF (`.gitattributes`). |
| Docs | Tables over prose; describe design, build and use. |

## Layout

| Path | Holds |
|---|---|
| `crates/vt-link` | transports (TCP, serial, relay, replay), the recorder, the read-only guard, the STN/ELM command layer, ISO-TP |
| `crates/vt-diag` | OBD and UDS reads, NRC names, DTC codes, vehicle profiles |
| `crates/vt-probe` | `vt-probe`, the first read of every module |
| `crates/vt-dash` | `vt-dash`, the dashboard; its pages are in `web/`, invented data to run it on in `demo/` |
| `crates/vt-log` | `vt-log`, live logging and the speedometer and tire check |
| `crates/asbuilt` | the as-built map and the factory-file decoder |
| `crates/console-proto` | the console-bridge relay's frame format, vendored from console-bridge ([its README](../crates/console-proto/README.md)) |
| `android/` | the OBD Bridge app and its `relay-client` and `qr` modules |
| `data/source/` | local inputs, reads and the as-built map (gitignored; [As-built data](../README.md#as-built-data)) |
| `tools/install-phone-app.sh` | builds the app with its relay pairings and installs it over adb; `--unpaired` builds one with none |

## Build and gates

| Part | Command |
|---|---|
| Rust | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run`, `cargo deny check` |
| Rust, with the local data | `cargo nextest run --run-ignored all` where `data/source/` holds the spreadsheet, the map and `factory.ab` |
| Android | `cd android && ./gradlew testDebugUnitTest assembleDebug` |
