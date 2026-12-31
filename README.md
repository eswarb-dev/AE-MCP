# AE-MCP

AE-MCP is a small Rust MCP stdio server for safe, read-only inspection of a locally running Adobe After Effects instance. Phase 1 establishes the repository, official `rmcp` transport, a bounded heartbeat/file bridge, and five tools:

- `ae_ping`
- `ae_connection_status`
- `ae_get_application_info`
- `ae_get_project_info`
- `ae_list_compositions`

The bridge is opt-in. It does not infer connectivity from `AfterFX.exe`; a fresh heartbeat written by the installed startup JSX is required. It never evaluates client-supplied scripts.

## Quick start

```powershell
.scriptsinstall-bridge.ps1 -DryRun
.scriptsinstall-bridge.ps1
# Enable the stated After Effects preference, then restart After Effects.
cargo run --release
```

Register the executable with a local MCP client using its stdio command. Use `scripts\doctor.ps1` for diagnostics and `scripts\uninstall-bridge.ps1` for safe removal. Phase 1 intentionally stops before editing, rendering, remote HTTP, or autonomous workflows.

