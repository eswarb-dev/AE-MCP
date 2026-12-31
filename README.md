# AE-MCP

AE-MCP is a Rust MCP stdio server for safe inspection and explicitly authorized controlled operations on a locally running Adobe After Effects instance. Phase 5 adds typed composition and layer mutation tools behind a disabled-by-default write gate; the existing inspection tools remain compatible.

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
- `ae_create_composition`
- `ae_create_text_layer`
- `ae_create_solid_layer`
- `ae_create_null_layer`
- `ae_rename_layer`
- `ae_delete_layer`

The bridge is opt-in. It does not infer connectivity from `AfterFX.exe`; a fresh heartbeat written by the installed startup JSX is required. Heartbeat timestamps are numeric Unix epoch milliseconds for compatibility with legacy ExtendScript. The adapter uses ES3-compatible syntax and never evaluates client-supplied scripts.

## Quick start

```powershell
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
# Enable the stated After Effects preference, then restart After Effects.
cargo run --release
```

All identifiers are stable numeric IDs; duplicate names are never resolved arbitrarily. Layer and project-item listings are paginated with a maximum page size of 50. Register the executable with a local MCP client using its stdio command. Use `scripts\doctor.ps1` for diagnostics and `scripts\uninstall-bridge.ps1` for safe removal. The bridge checks mailbox work every 250 ms and publishes heartbeat files at most once per second. Rust waits 2500 ms by default; `AE_MCP_REQUEST_TIMEOUT_MS` accepts a bounded value from 1000 to 10000 ms. If a request times out after host execution may have started, treat it as `outcome_unknown` and do not replay it.

Write tools reject requests unless `AE_MCP_WRITE_ENABLED=1`, `AE_MCP_WRITE_PROJECT_PATH` names an explicitly authorized disposable project, the request `project_path` matches that path, and `authorization` equals `AE_MCP_WRITE_AUTHORIZED`. The protected `D:\AE Projects\mcp-test.aep` is rejected by default. Delete additionally requires `confirmation=DELETE_LAYER` and `expected_name` matching the current layer. No arbitrary JSX is accepted.

