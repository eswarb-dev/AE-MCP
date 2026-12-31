# AE-MCP contributor guidance

AE-MCP is a Windows x64 MCP server with certified read-only inspection and explicitly gated Phase 5 mutations. Keep stdout reserved for MCP stdio frames; diagnostics belong on stderr. Do not add arbitrary JSX execution, rendering, remote endpoints, Electron, Docker, or credentials. Mutation tools must remain disabled by default, reject the protected `mcp-test.aep`, require an explicitly configured disposable project and per-request authorization, and preserve the single-instance serialized boundary and stale-heartbeat checks.

Validation:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```

