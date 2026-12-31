# AE-MCP Phase 3 report

## Implementation summary

Phase 3 adds seven read-only MCP tools while preserving Rust, Tokio, `rmcp`, stdio, the Phase 2 typed mailbox, UUID correlation, deadlines, stale-generation checks, cancellation markers, result bounds, and single-flight execution:

- `ae_get_composition_info`
- `ae_list_layers`
- `ae_get_layer_info`
- `ae_get_layer_transform`
- `ae_list_project_items`
- `ae_get_selection`

The existing five tools remain compatible. New requests use stable numeric composition/layer/item IDs rather than names, reject invalid IDs and page sizes, cap pagination at 50 items, and return explicit unsupported transform properties. The JSX adapter performs read-only metadata access only; it contains no arbitrary script execution, writes, saves, renders, or project mutations.

## Live host evidence

- After Effects executable: `D:\After Effects\App\Ae\AfterFX.exe`.
- Detected version: `16.1.1`.
- Active process: PID `10132`, responding `True`.
- Test project exists: `D:\AE Projects\mcp-test.aep`, final size `59,583` bytes.
- Installed startup JSX matches repository source by SHA-256: `963670DB21445009F0AC4C309D71B8E1E4B5F0238B4AE7C983C6E27E55F4BC44`.
- The scripting preference file contains `PREF_SCRIPTING_FILE_NETWORK_SECURITY = 1`.
- The existing installer dry-run was run before refreshing the project-owned bridge. The bridge was refreshed via the reversible uninstall/install scripts; no unrelated Adobe files were changed.
- AfterFX.exe remained open and responding throughout. No restart, close, save, render, footage upload, layer change, or project mutation was performed by AE-MCP.

The startup adapter did not load into the already-running AE session: no fresh heartbeat appeared after the supported one-time `AfterFX.exe -r` bootstrap attempt. The MCP connection result correctly reported `after_effects_process_detected=true`, `bridge_connected=false`, `bridge_responsive=false`, `status=connecting`. Consequently, actual project/composition/layer values could not be retrieved through the live bridge and are not fabricated here. The owner-controlled action required is to restart After Effects with the disposable test project open, then rerun the smoke probe; do not restart an unsaved production session.

## MCP and test results

- Real stdio MCP probe: initialization passed; tool discovery returned all 11 tools; structured calls passed for the five existing tools and all six new tools.
- Invalid page-size probes returned `invalid_page` without host access.
- Rust tests: 11 passed, 0 failed.
- Unit/mock coverage includes envelopes, duplicate names/IDs, invalid pages, explicit unsupported transforms, stale timestamps/generations, duplicate retention, queue overflow, partial files, and deadline-to-`outcome_unknown`.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: passed.
- `cargo build --release`: passed.
- Live AE smoke tests: skipped because the installed startup runtime was not loaded; no mock result is presented as live.

## Measurements and compatibility

The Phase 2 release measurements remain the only measured runtime figures: MCP initialization approximately 10.53 ms, resident memory approximately 6.65 MB at initialization, and idle CPU approximately 0% over the bounded sample. Phase 3 live bridge p50/p95/p99, host read latency, bounded concurrent reads, and project inspection timings remain pending the owner-controlled restart. The implementation uses documented ExtendScript `CompItem`, `Layer`, `ProjectItem`, transform-property, selection, and `app.scheduleTask` surfaces available to the installed 16.1.1 host; unsupported properties are returned explicitly rather than assumed.

## Recovery steps

If the host is stale, do not replay any `outcome_unknown` request. Run `scripts\doctor.ps1`, verify the heartbeat under the configured per-user temp directory, restart AE with the test project, confirm a new runtime generation, and rerun only read-only probes. Remove the project-owned bridge with `scripts\uninstall-bridge.ps1 -DryRun` followed by the non-dry-run command if recovery requires it.

## Project integrity

All AE-MCP operations in this phase are read-only. `D:\AE Projects\mcp-test.aep` was not opened, saved, renamed, relocated, closed, uploaded, or modified by the implementation or probes. Final observed SHA-256: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`.

## Phase 4 readiness

Phase 4 must wait for live certification, actual composition/layer/transform/selection values, bridge latency measurements, and restart/reconnect validation. Composition editing, keyframes, effects, expressions, rendering, arbitrary JSX, remote tunnels, and autonomous editing remain out of scope.

## Git checkpoint

Repository-local identity: `eswarb-dev <eswarbalu28@gmail.com>`; remote: `https://github.com/eswarb-dev/AE-MCP.git`; branch: `main`.

Required checkpoint message: `feat: add live AE project inspection tools`.

Phase 3 checkpoint SHA: `2990e8e710d61214912252618a2dd0d102bb6733`. A final documentation-only update records this SHA; the working tree is clean afterward.

