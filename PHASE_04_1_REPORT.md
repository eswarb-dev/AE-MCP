# AE-MCP Phase 4.1 Report — Final Live Transport Certification

## Outcome

The repository and installed bridge hashes match, and the Phase 4 source is present in the AE startup directory. The host was not live-certifiable during this run because heartbeat publication stopped before the MCP probe: AE was still a responding process, but the heartbeat aged from 135,187 ms to 144,303 ms during a bounded 10-second observation. No JSX was dispatched, AE was not restarted, and no uncertain request was replayed.

This report therefore records a blocked final live certification, not a successful 11-tool host certification.

## Installed bridge and heartbeat

- Repository JSX: `E:\Projects\Eswar\ae-mcp\bridge\extendscript\ae-mcp-startup.jsx`
- Installed JSX: `D:\After Effects\App\Ae\Scripts\Startup\AE-MCP-Startup.jsx`
- Repository SHA-256: `2C95EE5CED876C99271FB455C23DBEED43F22670050FBA932788F1FAAF7029ED`
- Installed SHA-256: `2C95EE5CED876C99271FB455C23DBEED43F22670050FBA932788F1FAAF7029ED`
- Last heartbeat generation: `jsx-1798724567467`
- Last heartbeat host metadata: AE `16.1.1x4`, project `mcp-test.aep`, 2 items, composition ID 2
- Heartbeat path: `D:\SIH\_tmp\ae-mcp\heartbeat.json`
- Freshness observation: 10/10 samples retained the same generation, but no timestamp advanced; age increased from 135,187 ms to 144,303 ms.
- AE process: present and `Responding=True`, PID `12552`; process presence was not treated as bridge connectivity.

## MCP tool probe

The actual MCP client initialized, but the bridge was stale before host-backed calls. The following outcomes are intentionally not counted as live host success:

| Tool | Result |
|---|---|
| `ae_ping` | MCP server passed; this is not a host read. |
| `ae_connection_status` | Returned `stale`, `bridge_connected=false`, `bridge_responsive=false`; heartbeat unavailable. |
| `ae_get_application_info` | Returned executable/process metadata, but `bridge_responsive=false`; not a live host response. |
| `ae_get_project_info` | Returned heartbeat fallback metadata; not a fresh mailbox response. |
| `ae_list_compositions` | Returned heartbeat fallback composition ID 2; not a fresh mailbox response. |
| `ae_get_composition_info` | Returned `bridge_unavailable`; no live response. |
| `ae_list_layers` | Returned `bridge_unavailable`; no live layer list and therefore no valid layer ID. |
| `ae_get_layer_info` | Not called because no layer ID was returned by a live `ae_list_layers` response. |
| `ae_get_layer_transform` | Not called because no layer ID was returned by a live `ae_list_layers` response. |
| `ae_list_project_items` | Returned `bridge_unavailable`; no live response. |
| `ae_get_selection` | Returned no fresh heartbeat; no live response. |

The previously observed AE 16.1.1 `Layer.id == null` compatibility defect is fixed in the installed hash-matching source with a numeric `layer.index` fallback, but that fallback could not be live-certified while the runtime was stale.

## Latency and timing

No valid Phase 4.1 p50/p95/p99 sample was recorded because the bridge was stale before host execution. The MCP calls that returned fallback or unavailable structures were excluded. Optional host receive/completion timestamp fields are present in the corrected protocol/JSX source, but no fresh host response was available from which to measure them.

The prior Phase 4 interim sample against the old 1000 ms bridge is not reused as Phase 4.1 evidence. It measured 10 end-to-end calls with p50 approximately 968.8 ms and p95/p99 approximately 1208.9 ms, but it predates the refreshed live runtime and is clearly labeled historical.

## Project integrity

The AEP SHA-256 after this run is:

`D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`

This matches the Phase 3.6 and Phase 4 recorded hash. No save, close, render, import, edit, or project overwrite occurred. The saved-file hash cannot establish the state of unrelated unsaved in-memory changes.

## Validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 19 tests
- `cargo build --release`: passed
- Mock/unit tests: 19 passed
- Corrected-bridge live host tests: blocked by stale heartbeat
- Live 250 ms latency sample: skipped because the host scheduler stopped publishing

## Recovery and limitations

The exact failure is after installation/initialization: the installed hash is correct and the last runtime generation is known, but scheduled heartbeat callbacks no longer execute. Since this phase forbids automatic restart or JSX dispatch, owner action is required: inspect the AE UI for a modal dialog or blocked operation, dismiss only an owner-understood dialog, and use the normal After Effects UI workflow to restart the host if needed. Then wait for a newly advancing heartbeat before starting a fresh MCP client. Do not replay any request that ended as `outcome_unknown`.

After freshness is restored, rerun the 11-tool probe in this order: composition listing, composition info, layer listing, layer info and transform using the returned layer ID, project items, selection, then application/project/connection/ping checks. Record only genuine mailbox responses as live certification.

## Phase 5 readiness

The read-only transport implementation and tests are ready for Phase 5 planning, but final live certification is not complete. Phase 5 should not rely on this run as proof of host responsiveness until the owner resolves the stale AE scheduler and the 11-tool live probe succeeds.

## Git checkpoint

This report is committed locally with:

`test: certify updated AE transport and layer inspection`

No push or force-push was performed.
