# AE-MCP Phase 2 report

## Implementation summary

Phase 2 extends the Phase 1 read-only bridge with a versioned file mailbox while preserving Rust, Tokio, `rmcp`, stdio transport, and all five MCP tool names. Requests and responses use protocol version 2, UUID request IDs, runtime generation IDs, typed allowlisted operations, deadlines, bounded 256 KiB envelopes, atomic temporary-file publication, cancellation markers, stale-generation rejection, duplicate-result retention, and a single-flight semaphore per AE instance.

The only host operations accepted by the JSX adapter are `get_application_info`, `get_project_info`, and `list_compositions`. Unknown operations, old protocol versions, expired requests, stale generations, malformed/oversized files, and cancellation markers are rejected. No arbitrary JSX execution, editing, rendering, or remote endpoint was added.

## Host evidence and live validation boundary

- Detected executable: `D:\After Effects\App\Ae\AfterFX.exe`.
- Product version: `16.1.1`.
- At validation time AfterFX.exe was running and responding (PID 10132), but the Phase 2 startup bridge had not yet run and no heartbeat existed.
- The existing installer dry-run was run first; it resolved the expected startup path without changes.
- The project-owned bridge was then installed at `D:\After Effects\App\Ae\Scripts\Startup\AE-MCP-Startup.jsx`. No existing file was overwritten.
- Adobe preference evidence found: `PREF_SCRIPTING_FILE_NETWORK_SECURITY = 1` in the user preference file.
- A restart of After Effects is still required to execute the installed Startup JSX. It was intentionally not performed because the active user project must not be closed or disrupted by this agent.

Required owner action for live validation: ensure a disposable empty/test project is open, verify `Edit > Preferences > Scripting & Expressions > Allow Scripts to Write Files and Access Network`, restart After Effects, then run `scripts\doctor.ps1` and the MCP smoke probe. Do not use an unsaved production project for this test.

Therefore no live project metadata, composition list, fresh heartbeat, busy-host result, or restart/reconnect result is claimed in this report. The observed MCP result while AE was running without the loaded bridge was `status=connecting`, `after_effects_process_detected=true`, `bridge_connected=false`, `bridge_responsive=false`.

## Test results

- Rust unit/transport tests: 8 passed, 0 failed.
- Covered: envelope round-trip/schema serialization, explicit operation allowlist, invalid timestamp, duplicate retained result, queue overflow, partial result/deadline-to-`outcome_unknown`, stale runtime generation, and MCP empty schema.
- Release MCP client probe: passed initialization, tool discovery, structured `ae_ping`, and all five tool invocations. Results correctly distinguished server running from bridge unavailable.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: passed.
- `cargo build --release`: passed.
- Live AE smoke test: skipped pending the owner-controlled restart above.
- Live busy/render/modal/reconnect/soak tests: skipped for the same reason; no mocked result is reported as live.

## Measurements

Measured on the actual Windows machine using the release binary:

| Metric | Observed |
|---|---:|
| MCP initialize response | 10.53 ms |
| Resident memory at initialize | 6.65 MB |
| Idle CPU over a 4 s sample | 0.0000% |
| Idle resident memory sample | 6.07 MB |
| Bridge-only p50/p95/p99 | pending live/restarted bridge |
| Live AE read latency | pending live/restarted bridge |
| Queue saturation/recovery/soak growth | unit coverage only; live measurement pending |

The benchmark script records release startup/memory and explicitly refuses to emit synthetic bridge latency numbers.

## Recovery and manual operations

If AE becomes stale or a request returns `outcome_unknown`, do not replay the request. Run `scripts\doctor.ps1`; inspect the per-user `%TEMP%\ae-mcp\requests`, `results`, and `cancel` files; restart After Effects with the test project; verify a new heartbeat/runtime generation; and retry only a new read-only inspection. If the project-owned adapter must be removed, run `scripts\uninstall-bridge.ps1 -DryRun`, review the path, then run it without `-DryRun`.

## Known limitations and Phase 3 readiness

The heartbeat and request polling both use AE's scheduled-task runtime. A modal dialog, render, or host-thread stall can therefore make the bridge stale; the Rust side fails closed and reports uncertainty instead of replaying work. Recovery is manual. A separate loopback broker was not added because Phase 2 has one local stdio client and the file bridge; adding a broker would expand the attack surface without improving the validated lifecycle yet.

Phase 3 is not started. The foundation is ready for a reviewed next phase only after live read-only validation, measured IPC/AE latency, restart recovery, and bounded soak testing are completed. Composition editing, keyframes, effects, rendering, arbitrary scripts, and autonomous editing remain out of scope.

## Git checkpoint

Repository-local identity: `eswarb-dev <eswarbalu28@gmail.com>`.

The required checkpoint commit is created after final validation with message:

`feat: add reliable AE request transport and live validation`

Phase 2 checkpoint SHA: `5d1ebab65275452e1d21633e3c863f4d06505919`. A final documentation-only commit records this SHA; the working tree is clean afterward.

