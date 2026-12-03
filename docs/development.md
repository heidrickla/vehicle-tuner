# Development

| Topic | Rule |
|---|---|
| Language | Rust for the core and CLIs (edition 2024, Rust 1.98 or newer); Kotlin for the Android app |
| Gates | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest run`, `cargo deny check`; for `android/`, `./gradlew testDebugUnitTest assembleDebug`. The GitHub workflow runs all of them. |
| Writes | Nothing is written to a vehicle until it is mapped (decision 7). Every line the desktop sends passes the read-only guard in `crates/vt-link/src/guard.rs`. |
| Vehicle data | Reads, factory files and VINs of real vehicles stay in `data/source/` (gitignored). Tests and fixtures use invented VINs. |
| Dependencies | Advisories are fixed by upgrading, never by an ignore entry in `deny.toml`. |
| Commits | Conventional Commits: `type(scope): description`, imperative, lowercase. |
| Line endings | LF (`.gitattributes`). |
| Docs | Tables over prose; describe design, build and use. |
