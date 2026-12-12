# Tasks

- [x] 1. Add `SandboxPayload` and `SandboxObjectPayload` in `src/ingest/payload.rs` (exported via `src/ingest/mod.rs`) supporting both string and structured-object `stdin.sandbox` JSON inputs with `extra` preservation and `as_str()`/`is_enabled()`/`from_mode()` helpers.
- [x] 2. Update `src/widgets/catalog/modes.rs` (`ModesWidget`, `SandboxWidget`, `VimModeWidget`) to read `SandboxPayload::as_str()`, treat `"off"` as non-warning default severity, and share `is_vim_enabled()` so omitted `vim.enabled` with non-empty `vim.mode` renders as active while explicit `vim.enabled == false` stays disabled.
- [x] 3. Update `src/widgets/mocks.rs` and existing unit tests for `SandboxPayload`.
- [x] 4. Add unit and integration tests in `src/ingest/payload.rs`, `src/widgets/catalog/modes.rs`, and `tests/ingest_payload_and_demand.rs` covering live Antigravity `sandbox` object payloads, omitted `vim.enabled` payloads, and a full sanitized live Antigravity payload.
- [x] 5. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --all-targets`, and confirm live piped rendering against `agy-stdin.json`.
