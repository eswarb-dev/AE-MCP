# AE-MCP Phase 3.2 report

## Scope and root cause

Phase 3.2 continues the live-certification attempt without adding writes, rendering, remote access, or arbitrary JSX. The Phase 3.1 root cause remains fixed: AE 16.1.1 does not provide `Date.prototype.toISOString`; the bridge now uses numeric `Date().getTime()` epoch milliseconds and Rust freshness uses the same representation.

The remaining live failure is different: after the refreshed bridge was installed, the current AfterFX.exe process started after installation, but no heartbeat, diagnostic file, request pickup, or response file appeared. A single bounded ES3 diagnostic was dispatched through `AfterFX.exe -r`; it produced no diagnostic file and no additional live evidence. No repeated bootstrap attempts or forced close were made. The exact unresolved stage is AE-side script dispatch/loading or an AE error before the first diagnostic file write; it is not safe to claim that the startup callback ran.

## Runtime evidence

- Executable: `D:\After Effects\App\Ae\AfterFX.exe`.
- Version: `16.1.1`.
- Current process was responding; its observed PID/start time changed during the owner/AE lifecycle while this phase was being checked. AE-MCP did not force-close it.
- Installed JSX path: `D:\After Effects\App\Ae\Scripts\Startup\AE-MCP-Startup.jsx`.
- Installed/repository bridge SHA-256: `D800BF0B57FE66CBDFDCB1D913FB467A947587AF30EBF736AC05163DD7BB2BF1`.
- Rust temp directory: `D:\SIH\_tmp\ae-mcp`.
- Heartbeat: absent; no numeric timestamp or runtime generation was observed.
- Mailbox request/result directories exist but contain no live request/response evidence.
- `scripts\doctor.ps1`: dependencies and AE executable detected; heartbeat warning remains.

### Stage isolation

| Stage | Result | Evidence |
|---|---|---|
| JSX initialization | not observed | no heartbeat or diagnostic output |
| File write permission | not observed in AE | diagnostic text file absent; preference evidence remains enabled |
| Heartbeat publication | failed/not reached | `heartbeat.json` absent |
| `app.scheduleTask` callback | not observed | diagnostic callback file absent |
| Request pickup | skipped | no live runtime generation to target |
| Response publication | skipped | no request pickup |

The diagnostic fixture is `bridge/extendscript/ae-mcp-diagnostic.jsx`. It uses only ES3 constructs, writes a project-owned temp text file, checks native JSON, accesses the current project read-only, and schedules one non-repeating callback. It did not modify the AEP.

## MCP certification

The real stdio MCP probe passed initialization and discovered all 11 tools. All 11 tool calls returned structured fail-closed results. `ae_ping` passed; `ae_connection_status` reported `after_effects_process_detected=true`, `bridge_connected=false`, `bridge_responsive=false`, and `status=connecting`; `ae_get_application_info` reported version `16.1.1` and the executable path. Project, composition, layer, transform, project-item, and selection calls reported no fresh bridge rather than fabricating host data. No host-returned IDs were available, so no live project metadata claim is made.

## Compatibility findings

The JSX source contains no `let`, `const`, arrow functions, template literals, optional chaining, nullish coalescing, `includes`, `map`, `filter`, `Object.keys`, or `toISOString`. Native JSON use is guarded. The runtime has an active global guard against duplicate scheduled tasks and a project-owned stop callback using `app.cancelTask`. The installed file matches the repository source.

## Tests and measurements

- Rust tests: 14 passed, 0 failed.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: passed.
- `cargo build --release`: passed.
- MCP initialization, discovery, and 11-tool invocation probe: passed independently of the host.
- Live AE smoke tests and host metadata: skipped/blocked because the runtime did not publish a heartbeat.
- Live p50/p95/p99, bridge round-trip, heartbeat stability, and bounded concurrency: skipped; no live evidence is substituted.
- Existing release measurements remain approximately 10.53 ms MCP initialization, 6.65 MB resident memory at initialization, and 0% idle CPU over the bounded sample.

## Project integrity

`D:\AE Projects\mcp-test.aep` was hashed before and after the Phase 3.2 bridge refresh/diagnostic attempt:

- Before: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`
- After: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`

The project remained unchanged. AE-MCP did not save, close, rename, relocate, render, upload, or modify it.

## Owner-safe recovery action

Because the process is already open, do not launch more `-r` commands. In After Effects, use `File > Scripts > Run Script File...` and select `E:\Projects\Eswar\ae-mcp\bridge\extendscript\ae-mcp-diagnostic.jsx`. This diagnostic is read-only and writes only `%TEMP%\ae-mcp\diagnostic.txt`. If it succeeds, inspect that file and then run the bridge file once through the same menu. If AE shows another script error, record its exact line. A single owner-controlled AE restart with `mcp-test.aep` open remains the fallback; do not use an unsaved production project.

## Phase 4 readiness

Phase 4 is not ready for live-dependent work. It requires a fresh heartbeat, runtime generation, actual project identity, composition/layer/transform/selection results, request/response correlation evidence, and latency measurements. All tools remain read-only.

## Git checkpoint

Repository-local identity: `eswarb-dev <eswarbalu28@gmail.com>`.

Phase 3.2 checkpoint SHA: `9931855af9e92f583200cdf85b6eadf20a32364e`. The working tree is clean after the checkpoint.

