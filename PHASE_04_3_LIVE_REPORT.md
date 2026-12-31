# AE-MCP Phase 4.3 Final Live Certification Report

## Result

Final live certification passed against the installed hash-matching bridge. All 11 MCP tools returned genuine results through the real stdio MCP client. The selection defect is resolved: the response decoded with numeric project-item indexes and `error_code:null`.

No JSX was dispatched, AE was not restarted, and the project was not saved, edited, rendered, imported, closed, or overwritten.

## Bridge and heartbeat

- Repository bridge SHA-256: `2462B840E1A13F740EB40B09291248B857ACA59F6541B3D960F20B9C5A06D0F3`
- Installed bridge SHA-256: `2462B840E1A13F740EB40B09291248B857ACA59F6541B3D960F20B9C5A06D0F3`
- AE host: `16.1.1x4`
- Runtime generation at certification: `jsx-1798726148902`
- Initial runtime status: `running`
- Initial callback count: `385`
- Initial scheduler interval: `250 ms`
- Initial heartbeat interval: `1000 ms`

60-second stability window:

- Samples: `60/60`
- Unique generations: `1`
- Runtime status: `running`
- Heartbeat age: minimum `46 ms`, maximum `1111 ms`
- Callback count: `417` to `629`, delta `212`
- Heartbeat timestamps advanced from `1798726268056` to `1798726327996`
- Missing samples: `0`

## Live MCP results

All calls were serialized through the single-flight bridge. No deadline or correlation failures occurred.

- `ae_ping`: passed; MCP server responded `ok:true`.
- `ae_connection_status`: passed; bridge connected/responsive, status `ready`, lifecycle `running`, callbacks reported by heartbeat, generation `jsx-1798726148902`.
- `ae_get_application_info`: passed; executable `D:\After Effects\App\Ae\AfterFX.exe`, version `16.1.1`, host metadata `16.1.1x4`.
- `ae_get_project_info`: passed; project open, `mcp-test.aep`, path `D:\AE Projects\mcp-test.aep`, item count `2`.
- `ae_list_compositions`: passed; composition ID `2`, `Valorant 2025.05.04 - 18.04.50.06.DVR`, 1920x1080, 60 fps, 180.25 seconds.
- `ae_get_composition_info`: passed using host-returned composition ID `2`; found, one layer, current time `0.0`.
- `ae_list_layers`: passed using composition ID `2`; returned host layer ID `1`, index `1`, footage layer, 0.0–180.25 seconds.
- `ae_get_layer_info`: passed using host-returned layer ID `1`; found, footage source, all read-only flags false.
- `ae_get_layer_transform`: passed using layer ID `1`; position `[960,540,0]`, scale `[100,100,100]`, rotation `0`, opacity `100`, anchor `[960,540,0]`.
- `ae_list_project_items`: passed; item ID `2` composition at index 1 and item ID `1` footage at index 2.
- `ae_get_selection`: passed; `active_composition_id:2`, `selected_layers:[]`, `selected_project_items:[{id:2,index:1,item_type:"composition",name:"Valorant 2025.05.04 - 18.04.50.06.DVR",parent_folder_id:0}]`, `error_code:null`.

The current host state has no selected layers but does have the composition selected as a project item. Selection was not changed to manufacture a different case. The successful response proves numeric index normalization and correct item type/ID handling. A valid empty selection is represented by empty arrays, `active_composition_id:null` when applicable, and `error_code:null`; that state was covered by regression tests but was not manufactured live.

## Latency

Successful live `ae_get_composition_info` sample:

- Sample size: `15`
- Successes: `15`
- Failures: `0`
- Latencies in ms: `217.1, 248.7, 262.5, 263.7, 373.8, 228.3, 262.7, 263.6, 326.7, 264.9, 248.9, 283.8, 338.3, 267.4, 263.2`
- p50: `263.6 ms`
- p95: `373.8 ms`
- p99: `373.8 ms`
- Minimum/maximum: `217.1 / 373.8 ms`

The full 11-tool probe had no deadline failures, stale-generation responses, or UUID mismatches. The slowest individual call was `ae_get_application_info` at approximately `1595.5 ms`, but it completed successfully and was not counted as a failure.

## Project integrity

- AEP SHA-256 before: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`
- AEP SHA-256 after: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`
- Integrity result: unchanged.

## Validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 22 tests
- `cargo build --release`: passed
- Live MCP tools: 11/11 passed
- Live latency sample: 15/15 successful
- Heartbeat stability: 60/60 successful

## Remaining limitations

The live run did not alter selection, so a live zero-selection state was not manufactured. AE modal dialogs or host-thread stalls can still make a future heartbeat stale; uncertain requests remain non-replayable. Host receive/completion timestamps exist in the mailbox protocol, but MCP tool payloads do not expose them directly; the reported latency is end-to-end MCP-to-response time.

## Phase 5 readiness

Phase 5 is ready to begin planning. The read-only bridge, selection normalization, lifecycle tracking, bounded scheduling, and live inspection certification are complete. Editing, rendering, arbitrary JSX, and remote access remain out of scope.

## Git checkpoint

This report is committed locally with:

`test: certify live AE selection and inspection`

Nothing was pushed.
