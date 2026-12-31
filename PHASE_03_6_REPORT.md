# AE-MCP Phase 3.6 Report — Live Bridge Certification

## Outcome

The installed bridge is live and publishing fresh heartbeats from After Effects 16.1.1x4. The read-only MCP server initialized successfully and exposed all 11 tools. The host/project identity and composition metadata were verified. Full certification is partial: the current 750 ms mailbox deadline is shorter than some observed `app.scheduleTask` turns, so several mailbox-backed reads returned bounded timeout/unknown results. No JSX was dispatched, After Effects was not restarted, and the project was not modified.

## Live evidence

- Repository: `E:\Projects\Eswar\ae-mcp`
- Host executable configured: `D:\After Effects\App\Ae\AfterFX.exe`
- Bridge: `D:\After Effects\App\Ae\Scripts\Startup\AE-MCP-Startup.jsx`
- Installed bridge SHA-256: `B66866687E0F3517A8FD42D9AA2DFF151BAE75CE58F01A4634E9F20FCD761F94`
- Runtime generation: `jsx-1798723464252`
- AE metadata: `16.1.1x4` (Rust process detection reports `16.1.1`)
- Project: `D:\AE Projects\mcp-test.aep`
- Project items: `2`
- Composition returned by the host/heartbeat: ID `2`, `Valorant 2025.05.04 - 18.04.50.06.DVR`, 1920x1080, 60 fps, 180.25 seconds
- Heartbeat path: `D:\SIH\_tmp\ae-mcp\heartbeat.json`
- Heartbeat remained present and fresh for 30 samples over 30 seconds; maximum observed file age was 1039 ms and the runtime generation did not change.

## Tool results

The following are actual calls from a real stdio MCP client against the running bridge. Calls were serialized to respect the single-flight mailbox. IDs supplied to composition-dependent calls were host-returned composition ID `2`; no layer ID was used as host-returned because the layer-list response did not complete successfully.

| Tool | Result |
|---|---|
| `ae_ping` | Passed; MCP initialization and ping completed. |
| `ae_connection_status` | Passed; process detected, bridge connected/responsive, generation `jsx-1798723464252`, fresh heartbeat. |
| `ae_get_application_info` | Passed; executable, version `16.1.1`, host metadata `16.1.1x4`. |
| `ae_get_project_info` | Returned project metadata: open `true`, `mcp-test.aep`, configured path, item count `2`; one call also reported `CancelledBeforeExecution` in its detail because the bounded deadline expired before host execution. |
| `ae_list_compositions` | Returned composition ID `2` and exact dimensions/timing; one serialized call reported `Unknown` while preserving heartbeat-backed composition data. |
| `ae_get_composition_info` | Passed; found ID `2`, one layer, 1920x1080, 60 fps, duration 180.25 s, current time 0.0. |
| `ae_list_layers` | Not certified: calls returned bounded `deadline_exceeded`/unknown responses and no layer ID. |
| `ae_get_layer_info` | Not certified: test ID `1` was not a host-returned ID and correctly returned `invalid_layer_id`. |
| `ae_get_layer_transform` | Not certified: no valid host-returned layer ID was available; response was bounded `deadline_exceeded` with unsupported/no-live-response fields. |
| `ae_list_project_items` | Not certified: bounded `deadline_exceeded` with an empty page. |
| `ae_get_selection` | Not certified: no fresh heartbeat response was available for that call; no selection was inferred. |

The MCP tool catalog reported all 11 expected tool names. UUID correlation and single-flight behavior were exercised by the persistent client and by an earlier bounded concurrent batch; contention was rejected or timed out rather than replayed automatically.

## Reliability and performance

- Heartbeat stability: 30/30 samples present; one runtime generation; maximum observed age 1039 ms.
- End-to-end `ae_get_composition_info` sample: 10 serialized live calls, all returned MCP responses; latencies in milliseconds were `860.6, 752.3, 755.0, 857.1, 854.5, 853.0, 756.0, 190.3, 852.4, 125.9`.
- Live-read latency: p50 approximately `756.0 ms`, p95 approximately `860.6 ms`, p99 approximately `860.6 ms` for this small sample (nearest-rank estimate). These include MCP and mailbox scheduling, not isolated AE execution.
- Release MCP initialization: `10.44 ms`.
- Release process working set during the benchmark: `6.94 MB`.
- Idle CPU and isolated bridge-only latency were not claimed: the available benchmark intentionally does not synthesize those values, and no AE restart or extra bridge dispatch was authorized in this phase.
- Queue behavior: concurrent reads demonstrated bounded single-flight contention; no unbounded request replay was performed.

## Project integrity

The test project SHA-256 was `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5` before certification and the same value after certification. No save, close, render, import, composition creation, layer creation, or JSX dispatch was performed. This hash proves saved-file integrity only; it cannot prove that an unrelated unsaved in-memory state was unchanged.

## Validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 17 tests
- `cargo build --release`: passed
- Mock/unit coverage includes envelopes, duplicate requests, stale generations, partial files, queue overflow, read-only allowlists, and timeout/unknown behavior.
- Live tests are distinguished above from mock/unit tests; the live layer/project-item/selection calls remain incomplete because of the observed deadline behavior.

## Limitations and recovery

The bridge heartbeat is healthy, but the mailbox deadline is close to or below the one-second scheduled callback cadence. A timeout after execution may be uncertain; the client must not replay it automatically. For recovery, stop the MCP client, wait for a fresh heartbeat, and start one new client request at a time. If the runtime becomes stale, use the documented manual procedure: stop the MCP client, close/reopen After Effects through the owner’s normal UI workflow, confirm the installed startup JSX hash, then wait for a new heartbeat before reconnecting. Do not delete mailbox files or manually repeat an uncertain operation without inspecting its request ID/result state.

## Phase 4 readiness

The read-only foundation is suitable for further controlled work, but Phase 4 should first address the observed mailbox scheduling/deadline mismatch and add a live integration harness for layer, project-item, and selection calls. No editing, rendering, arbitrary JSX, or remote access was added in this phase.

## Git checkpoint

This report was prepared from checkpoint `c8752c330433eab61f8fb35b6979d19fc3c32c0d`. The Phase 3.6 certification commit is created after this report and is local only; nothing is pushed.
