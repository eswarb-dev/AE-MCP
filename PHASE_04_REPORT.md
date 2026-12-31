# AE-MCP Phase 4 Report — Low-Latency Transport and Live Inspection

## Outcome

Phase 4 transport changes are implemented and validated offline. The verified root cause of the Phase 3.6 failures was a 750 ms Rust deadline against an approximately 1000 ms AE scheduled-task cadence. The source bridge now checks mailbox work every 250 ms while limiting heartbeat publication to once per second. Rust now uses a bounded configurable deadline with a 2500 ms default. A separate AE 16.1.1 defect was also verified: `Layer.id` can serialize as `null`; the source bridge now uses the host-derived layer index as a numeric fallback.

The corrected JSX was not installed or dispatched because the phase explicitly prohibited automatic host modification/restart. Therefore, final live certification of the 250 ms scheduler and layer fallback remains owner-gated.

## Changes

- `AE_MCP_REQUEST_TIMEOUT_MS` controls the Rust request deadline.
- Accepted range is 1000–10000 ms; values outside the range and invalid values are clamped/fall back to 2500 ms.
- Request envelopes now carry a submission timestamp.
- Response envelopes accept optional host receive and completion timestamps for phase timing.
- JSX mailbox polling interval: 250 ms.
- JSX heartbeat publication interval: 1000 ms.
- Heartbeat writes are no longer performed on every scheduler callback.
- AE 16.1.1 layer identifier compatibility: use `Layer.id` when numeric; otherwise use `layer.index` for lookup and returned metadata.
- Single-flight execution, UUID correlation, generation checks, cancellation markers, bounded retention, and no automatic replay of uncertain requests remain unchanged.
- All host operations remain read-only.

## Root cause and timing model

Before the change, the request deadline was 750 ms but the host inspected only one request per 1000 ms callback. A request arriving just after a callback could expire before pickup. The original Phase 3.6 live sample was 10 calls with latencies `860.6, 752.3, 755.0, 857.1, 854.5, 853.0, 756.0, 190.3, 852.4, 125.9` ms; nearest-rank p50 was approximately 756.0 ms and p95/p99 approximately 860.6 ms. Queue wait is bounded by single-flight admission: a concurrent second request is rejected rather than queued indefinitely. Host scheduling delay is observable only after the refreshed JSX reports the optional timestamps; host execution itself is not separately instrumented in this phase.

## Interim live validation

These calls used the new Rust release binary against the unchanged installed Phase 3.6 bridge. They are genuine live calls, but they do not certify the new JSX until manual refresh.

- `ae_ping`: passed.
- `ae_connection_status`: passed; AE detected, heartbeat fresh, runtime `jsx-1798723464252`.
- `ae_get_application_info`: passed; executable `D:\After Effects\App\Ae\AfterFX.exe`, host `16.1.1x4`.
- `ae_get_project_info`: passed; open `mcp-test.aep`, path `D:\AE Projects\mcp-test.aep`, 2 items.
- `ae_list_compositions`: passed; composition ID 2, 1920x1080, 60 fps, 180.25 seconds.
- `ae_get_composition_info`: passed; composition ID 2 found, one layer, current time 0.0.
- `ae_list_project_items`: passed; item ID 2 composition and item ID 1 footage were returned.
- `ae_list_layers`: not certified against corrected source; old bridge returned `invalid_response: invalid type: null, expected u64`, proving the `Layer.id` compatibility defect.
- `ae_get_layer_info`: skipped until `ae_list_layers` returns a genuine host-derived layer ID.
- `ae_get_layer_transform`: skipped until a genuine host-derived layer ID is available.
- `ae_get_selection`: returned a live response with no active composition and empty selections, but its detail reported no fresh heartbeat for that individual mailbox call.

No structured timeout was treated as a successful host inspection. Composition ID 2 was used only where it was returned by the host. No layer ID was invented.

## Performance

- Interim live sample: 10 serialized `ae_get_composition_info` calls against the unchanged 1000 ms bridge; all 10 returned MCP responses.
- Interim end-to-end values: `107.5, 1208.9, 969.4, 1071.8, 1072.9, 955.3, 1172.9, 964.4, 959.0, 968.8` ms.
- Interim nearest-rank p50: `968.8 ms`; p95/p99: `1208.9 ms`.
- This is not an after-scheduler comparison: the installed bridge remained at hash `B66866687E0F3517A8FD42D9AA2DFF151BAE75CE58F01A4634E9F20FCD761F94`.
- Release MCP initialization: `132.46 ms` in the benchmark process.
- Release working set: `6.98 MB`.
- Idle CPU was not claimed; the benchmark does not measure it.
- A corrected 250 ms live p50/p95/p99 sample requires the owner to refresh the installed JSX and restart AE through the normal UI workflow.

## Reliability tests

Offline tests cover bounded deadlines, duplicate retention, queue overflow, partial files, stale generations, cancellation/deadline unknown outcomes, read-only dispatch, scheduler/heartbeat separation, and ES3 source constraints. A simulated clock was not required for the pure deadline clamp; live callback-boundary tests remain owner-gated because changing the installed scheduler was prohibited.

Validation results:

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 19 tests
- `cargo build --release`: passed
- Actual MCP client probe: passed initialization and interim live reads listed above
- Mock/unit tests: 19 passed
- Corrected-bridge live tests: not run; installed bridge was intentionally left unchanged

## Project integrity

The saved AEP was not modified, saved, closed, rendered, imported, or overwritten. Its SHA-256 before and after the Phase 4 checks was `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`. The installed bridge remains the previous hash shown above. The repository bridge source hash is now `BD246E8CAAA037FBAEB2E1053D10F78C93FBB9DD25633E1C2B3341E3B1EF80E0`.

## Manual refresh required

After closing the MCP client and when the owner is ready to refresh the host:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Then restart After Effects through its normal UI workflow, keep the scripting permission enabled, wait for a fresh heartbeat, and verify the installed bridge SHA-256 equals `BD246E8CAAA037FBAEB2E1053D10F78C93FBB9DD25633E1C2B3341E3B1EF80E0`. Run the MCP probe one request at a time, obtain the layer ID from `ae_list_layers`, and then call `ae_get_layer_info` and `ae_get_layer_transform` with that returned ID. Do not replay any request that previously ended as `outcome_unknown`.

## Remaining limitations and Phase 4 readiness

The Rust transport is ready for the refreshed bridge, but this checkpoint cannot claim full corrected-bridge live certification, a measured 250 ms latency distribution, separate host execution duration, or idle CPU. AE modal dialogs and scheduler stalls can still exceed any bounded deadline; uncertain requests remain non-replayable. No editing, rendering, arbitrary JSX, remote endpoint, or project mutation was added.

## Git checkpoint

The requested local commit is created after validation with message `fix: align AE mailbox deadlines and certify live inspection`. Nothing was pushed.
