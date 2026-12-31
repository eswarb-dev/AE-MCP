# AE-MCP Phase 4.2 Report — Scheduler Stability and Live Recovery

## Outcome

The stale runtime recovered before live certification began. Existing evidence shows the previous runtime stopped after successful callbacks and heartbeat writes, then a later initialization registered a new runtime and scheduled task. There is no evidence of a publication failure or duplicate-runtime guard blocking that later recovery. The current installed bridge is the pre-Phase-4.2 source; lifecycle hardening is implemented in the repository and requires the documented manual refresh before it is active in AE.

## Root-cause evidence

Supported by logs:

- The prior stale interval had a frozen heartbeat and no advancing timestamp.
- The log before recovery contained successful `heartbeat_write=ok` and `callback_execution=ok` entries.
- A later entry shows `entry=ok`, `runtime_registration=ok`, `scheduling=ok:1:250`, followed by repeated callback execution and successful heartbeat publication.
- The recovered runtime generation is `jsx-1798724854824`, distinct from the earlier stale generation.
- The running AE process was present and responsive; process presence alone did not imply bridge health.

Not supported by evidence:

- No heartbeat serialization, file-open, write, close, or rename failure was observed during recovery.
- No callback exception or repeated failure-backoff suspension was observed.
- No duplicate-runtime guard prevented the recovered startup.
- A modal dialog or host-thread blockage cannot be ruled out from files alone, but the stopped callback progress is consistent with a scheduler/host stall. The owner must inspect the AE UI if the stale state recurs.

## Lifecycle hardening

The repository bridge now includes:

- Explicit runtime states: `starting`, `running`, `ready`, `degraded`, `suspended`, and `stopped`.
- Callback progress counters, last callback timestamp, last heartbeat timestamp, scheduler/heartbeat intervals, and lifecycle fields in heartbeat metadata.
- Bounded diagnostics and failure logging already present, with explicit callback/scheduler error stages.
- Owned scheduled-task cancellation that clears the task ID.
- A stale-runtime replacement rule: an active prior runtime with callback progress older than five seconds has its owned task cancelled and is replaced; a recent active runtime remains protected by the duplicate guard.
- Rust connection reporting that includes heartbeat lifecycle and callback count when those fields are present; suspended/stopped fresh heartbeats are reported as stale.
- No automatic replay of uncertain requests.

The installed runtime was not modified or dispatched during this phase. Its hash remains the prior Phase 4 hash, while the repository source includes the lifecycle changes.

## Live validation against the running host

The live bridge was fresh at probe start. All calls were made through a real stdio MCP client, serialized through the single-flight boundary, without JSX dispatch or AE restart.

- `ae_ping`: passed.
- `ae_connection_status`: passed; AE detected, bridge connected/responsive, status `ready`, fresh heartbeat, generation `jsx-1798724854824`.
- `ae_get_application_info`: passed; AE `16.1.1x4`, executable `D:\After Effects\App\Ae\AfterFX.exe`.
- `ae_get_project_info`: passed; `mcp-test.aep`, configured path, open `true`, 2 items.
- `ae_list_compositions`: passed; composition ID `2`, 1920x1080, 60 fps, 180.25 seconds.
- `ae_get_composition_info`: passed for host-returned composition ID `2`; one layer, current time 0.0.
- `ae_list_layers`: passed; returned host-compatible layer ID `1`, index `1`, footage layer, 0.0–180.25 seconds.
- `ae_get_layer_info`: passed using returned layer ID `1`; footage source and read-only flags returned.
- `ae_get_layer_transform`: passed using returned layer ID `1`; position `[960,540,0]`, scale `[100,100,100]`, rotation `0`, opacity `100`, anchor `[960,540,0]`.
- `ae_list_project_items`: passed; item ID `2` composition and item ID `1` footage.
- `ae_get_selection`: attempted three times; each returned `No fresh heartbeat is available`. This is recorded as a live failure, not a successful empty-selection inspection.

The layer-index fallback is live-verified indirectly by the returned numeric layer ID `1` and successful subsequent layer-info/transform lookups, but the installed source predates the lifecycle-only changes and does not expose callback metadata fields.

## Heartbeat stability

- Window: 60 seconds, one sample per second.
- Samples: 60/60 present.
- Unique runtime generations: 1 (`jsx-1798724854824`).
- Timestamps advanced from `1798725096303` to `1798725155440`.
- Minimum observed file age: 43 ms.
- Maximum observed file age: 1126 ms.
- No missing heartbeat sample occurred.

## Latency

Successful live `ae_get_composition_info` sample: 15 serialized calls, 15 successes, 0 failures.

- Values in ms: `92.4, 276.7, 332.0, 251.9, 332.4, 254.4, 255.2, 331.2, 266.0, 331.9, 252.8, 254.0, 330.5, 252.6, 332.2`.
- Nearest-rank p50: `266.0 ms`.
- p95: `332.4 ms`.
- p99: `332.4 ms`.
- No deadline failures in this sample.
- Host receive/completion timing metadata was not available from the installed pre-Phase-4.2 bridge response; the source protocol supports those optional fields.

## Hashes and project integrity

- Repository bridge SHA-256 after lifecycle changes: `82484FE63D43B2C71A2CDE138715A74219D43350328EAACDC9A179B265029910`.
- Installed bridge SHA-256 during live certification: `2C95EE5CED876C99271FB455C23DBEED43F22670050FBA932788F1FAAF7029ED`.
- AEP SHA-256 before/after: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`.
- No save, close, edit, render, import, or overwrite occurred.

## Validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 20 tests
- `cargo build --release`: passed
- Live MCP calls: 11 tools attempted; 10 produced successful read/server results, selection remained a live failure.
- Mock/lifecycle tests: 20 passed, including stalled-runtime replacement, callback progress, deadline, stale-generation, cancellation, queue, and partial-file cases.

## Manual refresh and recovery

Because the JSX changed after live certification, the owner must refresh it before lifecycle fields and stale-runtime replacement are active in AE:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Then restart After Effects through its normal UI workflow, keep scripting permissions enabled, and verify the installed hash equals `82484FE63D43B2C71A2CDE138715A74219D43350328EAACDC9A179B265029910`. If heartbeat stops, inspect AE for a modal or blocked host operation; do not replay uncertain requests. The runtime status file and heartbeat lifecycle fields should be used to distinguish `degraded`, `suspended`, and stale progress.

## Phase 5 readiness

The transport and lifecycle hardening are ready for Phase 5 planning. Final readiness remains conditional on resolving the recurring `ae_get_selection` live response issue and refreshing the lifecycle-hardened JSX. No editing, rendering, arbitrary JSX, or remote endpoint was added.

## Git checkpoint

This report is committed locally with an accurate Phase 4.2 message. Nothing was pushed.
