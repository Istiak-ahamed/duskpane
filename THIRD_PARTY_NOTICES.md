# Third-Party Notices

Duskpane relies on open-source Rust crates maintained by the community. Each dependency remains under its own license.

## Core Dependencies

| Crate | License | Purpose |
| --- | --- | --- |
| `serde` | MIT OR Apache-2.0 | Configuration serialization/deserialization |
| `serde_json` | MIT OR Apache-2.0 | JSON configuration format |
| `windows` | MIT OR Apache-2.0 | Official Microsoft Win32 / DirectComposition / Direct2D bindings for Rust |
| `windows-numerics` | MIT OR Apache-2.0 | Vector and matrix math types for Direct2D / DirectComposition |
| `rusqlite` | MIT | Local-only bundled SQLite persistence for Screen Score and break streaks |
| `winresource` | MIT | Build-time Windows icon, manifest, and version resource embedding |

Additional dependencies added in subsequent milestones (such as `windows`, `tracing`, and `rusqlite`) will be recorded here with their licenses and upstream URLs as they are introduced.
