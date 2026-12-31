# AE-MCP Phase 5.1 Report — Mutation Reliability

## Outcome

Mutation reliability hardening is implemented and validated offline. Live write certification is pending because no owner-authorized disposable AEP was supplied. The protected `D:\AE Projects\mcp-test.aep` was never enabled for writes and remains unchanged.

## Reliability fixes

- `executeMutation` distinguishes validation rejection, completed mutation, `partially_completed`, and `outcome_unknown`.
- Mutation responses include completed steps and mutation-start state when an exception occurs after execution begins.
- A composition created before a later background-color failure is reported as partial, not rejected.
- Optional text properties are reported through completed steps and metadata; unsupported font/position application is not silently presented as a fully applied mutation.
- A durable per-request execution marker is written before a mutation starts and finalized with its response afterward.
- If result publication fails, the request remains available for response republishing while the execution marker prevents a second mutation.
- If a durable marker is unreadable or execution tracking cannot be written, the bridge returns uncertainty and does not execute/replay the mutation.
- Duplicate mutation delivery returns the retained/durable response rather than executing again.
- Rename now requires `expected_name`, and delete already requires `expected_name` plus `confirmation=DELETE_LAYER`; this prevents a numeric layer-index fallback from silently targeting a different layer after reordering.
- UUID and runtime-generation correlation, single-flight execution, bounded deadlines, bounded retention, and no automatic replay remain unchanged.

## Authorization and safety

Write mode remains disabled unless all gates pass:

- `AE_MCP_WRITE_ENABLED=1` (or true/yes);
- `AE_MCP_WRITE_PROJECT_PATH` identifies an owner-authorized disposable AEP;
- the request path matches the configured path;
- the configured path is not the protected `D:\AE Projects\mcp-test.aep`;
- per-request authorization is `AE_MCP_WRITE_AUTHORIZED`;
- a fresh heartbeat confirms the open project identity;
- typed Rust and JSX validation succeeds.

No automatic project creation, deletion, save, rollback, render, import, arbitrary JSX, or shell execution was added. Undo groups provide history grouping only and are not claimed as transactions.

## Test results

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 25 tests
- `cargo build --release`: passed
- Actual MCP tools/list: 17 tools
- Actual MCP write probe with write mode disabled: rejected with `error_code=write_disabled`; no mutation request was executed.
- Mock/offline mutation reliability tests: 25 passed, including unsafe validation, delete confirmation, stale generation, partial responses, duplicate retention, queue overflow, lifecycle stalls, and durable-marker source checks.
- Live write tests: pending; no authorized disposable project.

## Live versus mocked evidence

Read-only live regression remains certified from Phase 4.3. Phase 5.1 did not execute a mutation against AE. The write-disabled MCP rejection is a real client integration result; mutation success, partial host failure, response-publication failure, and restart recovery remain mock/offline evidence only.

## Performance and integrity

The existing live read regression remains 10/10 successful with p50 `250.1 ms` and p95/p99 `341.7 ms`. No write latency or mutation soak claim is made because writes were disabled. The protected AEP SHA-256 remains `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`; no save, edit, render, import, close, or overwrite occurred.

## Hashes and refresh

- Repository bridge after Phase 5.1: `1C9E480AAB68B6CA555AA3C277779845F7DC293E14704F27F1D438BCBBBFBE00`
- Installed bridge during this phase: `2462B840E1A13F740EB40B09291248B857ACA59F6541B3D960F20B9C5A06D0F3`

The installed bridge must be refreshed manually before any mutation test:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Restart AE through its normal UI workflow, verify the installed hash equals the repository hash above, and keep `AE_MCP_WRITE_ENABLED` unset unless the owner has explicitly opened a disposable project. Never set the write path to `D:\AE Projects\mcp-test.aep`.

## Live write procedure when authorized

Use only an owner-authorized disposable path such as `D:\AE Projects\ae-mcp-write-test.aep`; do not assume it exists. Verify the fresh heartbeat and path first. Create one composition, then text/solid/null layers, rename only a newly created layer with its returned ID and expected name, and delete only that newly created layer with explicit confirmation. After each mutation, verify through read-only tools. Stop immediately on any `outcome_unknown`, partial result, stale generation, target mismatch, or publication failure. Leave saving to the owner.

## Phase 6 readiness

The controlled mutation API is ready for owner-authorized disposable-project testing. Phase 6 should wait for live create/rename/delete certification and should not add keyframes, effects, expressions, rendering, arbitrary JSX, remote tunnels, or autonomous editing.

## Git checkpoint

This report is committed locally with the Phase 5.1 implementation. The final execution summary records the local/remote SHA and push status.
