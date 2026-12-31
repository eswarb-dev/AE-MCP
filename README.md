# AE-MCP

AE-MCP is a small Rust MCP stdio server for safe, read-only inspection of a locally running Adobe After Effects instance. Phase 3 adds typed composition, layer, transform, project-item, and selection inspection over the Phase 2 versioned mailbox.

- `ae_ping`
- `ae_connection_status`
- `ae_get_application_info`
- `ae_get_project_info`
- `ae_list_compositions`
- `ae_get_composition_info`
- `ae_list_layers`
- `ae_get_layer_info`
- `ae_get_layer_transform`
- `ae_list_project_items`
- `ae_get_selection`

The bridge is opt-in. It does not infer connectivity from `AfterFX.exe`; a fresh heartbeat written by the installed startup JSX is required. Heartbeat timestamps are numeric Unix epoch milliseconds for compatibility with legacy ExtendScript. The adapter uses ES3-compatible syntax and never evaluates client-supplied scripts.

## Quick start

```powershell
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
# Enable the stated After Effects preference, then restart After Effects.
cargo run --release
```

All identifiers are stable numeric IDs; duplicate names are never resolved arbitrarily. Layer and project-item listings are paginated with a maximum page size of 50. Register the executable with a local MCP client using its stdio command. Use `scripts\doctor.ps1` for diagnostics and `scripts\uninstall-bridge.ps1` for safe removal. If a request times out after host execution may have started, treat it as `outcome_unknown` and do not replay it. Phase 3 still stops before editing, rendering, remote HTTP, or autonomous workflows.

