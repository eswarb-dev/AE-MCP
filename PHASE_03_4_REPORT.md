# AE-MCP Phase 3.4 report

## Diagnosis

The owner’s diagnostic proved that AE 16.1.1 can execute ES3-compatible JSX, write the temp directory, access the current project, scan one composition, and execute a one-shot `app.scheduleTask` callback. The main bridge still produced no heartbeat because its initialization path had no stage logging and its runtime guard could permanently short-circuit retries after a failed initialization.

Source-verified defect:

```jsx
if ($.global.AE_MCP_RUNTIME && $.global.AE_MCP_RUNTIME.active) return;
```

The bridge registered `active:true` before heartbeat generation and scheduling. If initialization threw or failed before `taskId` was assigned, a later manual run returned immediately and never attempted heartbeat publication. The corrected guard returns only when an active runtime has a non-null scheduled task ID; an active runtime with no task ID is logged and cleared as stale pre-schedule state.

## Fixes

`bridge/extendscript/ae-mcp-startup.jsx` now has bounded, non-JSON diagnostic logging at `%TEMP%\ae-mcp\bridge-init.log` for:

- entry
- JSON availability
- directory creation
- runtime registration
- heartbeat begin/snapshot/write
- scheduling
- callback execution
- callback/heartbeat/scheduling errors

Exceptions include name, description/message, and line number where available. Heartbeat generation/publication and callback processing are wrapped so one failure does not create repeated modal alerts or an unbounded retry loop. The bridge remains read-only and only writes project-owned temporary IPC/log files.

## Offline evidence

- Repository bridge SHA-256 after fix: `F26FF8A43754F31D75F3B2668846DF853E8D268FE98375DFCC45004F5EEAC0FD`.
- Installed bridge SHA-256: `D800BF0B57FE66CBDFDCB1D913FB467A947587AF30EBF736AC05163DD7BB2BF1`.
- The installed bridge was intentionally not modified or dispatched in Phase 3.4.
- The known good manual diagnostic showed `initialization=ok`, `json=native`, `app_project=present`, `project_items=2`, `composition_scan=1`, `schedule_setup=ok`, and `schedule_callback=ok`.
- No additional JSX was dispatched, no `AfterFX.exe -r` was run, and AE was not restarted or force-closed in this phase.

The installed/repository hash mismatch is expected until the owner manually refreshes the project-owned bridge. No claim is made that the corrected bridge has executed in AE yet.

## Project integrity

Current saved project hash: `D:\AE Projects\mcp-test.aep` → `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`.

The AEP was not opened, modified, saved, closed, renamed, relocated, rendered, or overwritten by this phase. A saved-file hash cannot prove that no unsaved in-memory state exists; no new composition is attributed to AE-MCP.

## Tests

- Rust tests: 16 passed, 0 failed.
- Added regression coverage for diagnostic stages, stale-runtime recovery, and read-only dispatch exclusion.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: passed.
- `cargo build --release`: passed.
- Live host validation: not run by design; host dispatch was paused per instructions.

## Exact manual refresh/run procedure

1. In the repository, run `scripts\install-bridge.ps1 -DryRun` and review the target.
2. Run `scripts\uninstall-bridge.ps1` to remove only the existing AE-MCP-owned file.
3. Run `scripts\install-bridge.ps1` to install the corrected bridge.
4. In AE, use `File > Scripts > Run Script File...` and select `E:\Projects\Eswar\ae-mcp\bridge\extendscript\ae-mcp-startup.jsx` once.
5. Inspect `%TEMP%\ae-mcp\bridge-init.log` and `heartbeat.json` before running the MCP probe.
6. Do not save, close, render, or modify `mcp-test.aep`.

The owner should stop if the log reports an error and provide its exact stage/line. No automatic dispatch is recommended.

## Phase 4 readiness

Phase 4 remains blocked until the corrected installed bridge produces a fresh heartbeat and the 11 read-only MCP tools are validated against actual host IDs and metadata. No editing, rendering, arbitrary JSX, or remote access was added.

## Git checkpoint

Repository-local identity: `eswarb-dev <eswarbalu28@gmail.com>`.

Phase 3.4 checkpoint SHA: `d56bd2d8ff7fcf58fe8e09fd56063694c8b6b225`. The working tree is clean after the checkpoint.

