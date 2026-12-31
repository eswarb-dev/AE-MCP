# AE-MCP contributor guidance

AE-MCP Phase 1 is a Windows x64, read-only MCP server. Keep stdout reserved for MCP stdio frames; diagnostics belong on stderr. Do not add arbitrary JSX execution, project mutation, rendering, remote endpoints, Electron, Docker, or credentials. Any host-facing change must preserve the single-instance serialized boundary and stale-heartbeat checks.

Validation:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```

