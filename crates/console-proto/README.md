# console-proto

The frame format of the console-bridge relay, which `vt-link`'s relay transport speaks.

This crate is a vendored copy, so this repository builds on its own:

| | |
|---|---|
| Origin | console-bridge's `proto` crate (`console-proto` 0.1.0), by the same author |
| Version | console-bridge commit `b2e1775e5e1d`; `src/` is unchanged from it |
| License | MIT, see [LICENSE](LICENSE) |

Only `Cargo.toml` differs from the original: it names its own dependencies instead of console-bridge's workspace ones. Take a newer upstream version by copying `src/` again and updating the commit above.
