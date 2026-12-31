# AE-MCP Phase 3.5 report

## Verified root cause

The live bridge log reported `json_check=missing`, followed by `heartbeat_write=failed`. The old bridge treated native JSON availability as a prerequisite:

```jsx
if (!jsonAvailable) return false;
```

Therefore `writeAtomic()` returned before serialization, file open, file write, file close, or temporary-file rename. The failure was a JSON-runtime compatibility gate, not an AE project write failure. The standalone diagnostic reported `json=native` because it ran in a different/direct script context; the startup bridge context did not expose a usable native JSON object. The new bridge no longer depends on that context-specific native object.

## Compatibility strategy

The bridge now uses a local ES3-compatible JSON codec for all mailbox and heartbeat data, whether native JSON is present or absent. It does not use `eval`, `Function`, global prototype changes, or arbitrary execution. The codec handles strings, quotes, backslashes, control characters, `\\uXXXX` escapes, Unicode code units, null, booleans, finite numbers, arrays, and objects. Its parser rejects malformed/trailing data and the existing 256 KiB file limit remains enforced.

Native JSON availability is logged for diagnosis, but it no longer controls whether heartbeat publication is attempted.

## Publication diagnostics and recovery

Heartbeat publication now logs bounded stages:

`heartbeat_serialization`, `file_open`, `file_write`, `file_close`, `file_remove`, `file_rename`, and `serialization_or_write_error`.

After three consecutive callback publication failures, the project-owned scheduler is cancelled, runtime status becomes suspended, and `%TEMP%\ae-mcp\bridge-status.txt` records `state=suspended` and the reason. This prevents repeated per-second failure logging and leaves a recoverable diagnostic state. Duplicate runtime protection remains active.

## Hash status

- Corrected repository bridge: `B66866687E0F3517A8FD42D9AA2DFF151BAE75CE58F01A4634E9F20FCD761F94`.
- Currently installed bridge: `F26FF8A43754F31D75F3B2668846DF853E8D268FE98375DFCC45004F5EEAC0FD`.
- The installed file was not modified or dispatched automatically in Phase 3.5.

## Project integrity

`D:\AE Projects\mcp-test.aep` remains at SHA-256 `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`. No project was opened, saved, closed, modified, rendered, or overwritten.

## Tests and validation

- Rust tests: 17 passed, 0 failed.
- Added regression coverage for local codec markers, escaping/parser strategy, publication-stage diagnostics, and bounded scheduler suspension.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: passed.
- `cargo build --release`: passed.
- No JSX dispatch, AE restart, or `AfterFX.exe -r` invocation was performed.
- Live heartbeat/latency validation remains pending manual refresh and owner-controlled execution.

## Manual refresh and runtime restart

1. Run `scripts\install-bridge.ps1 -DryRun` and verify the target is the project-owned Startup path.
2. Run `scripts\uninstall-bridge.ps1` to remove only the old AE-MCP-owned file.
3. Run `scripts\install-bridge.ps1` to install the corrected bridge.
4. In AE, run `E:\Projects\Eswar\ae-mcp\bridge\extendscript\ae-mcp-startup.jsx` once through `File > Scripts > Run Script File...`, or restart AE once under owner control with the disposable test project open.
5. Inspect `%TEMP%\ae-mcp\bridge-init.log`, `heartbeat.json`, and, if needed, `bridge-status.txt`.
6. Only after a fresh heartbeat appears, run the MCP probe.

Do not save, close, render, or modify the test project. If the scheduler suspends, inspect the logged stage and fix that stage before manually retrying.

## Phase 4 readiness

Phase 4 remains blocked until the corrected bridge is manually loaded, heartbeat publication succeeds, and all 11 read-only tools return actual host metadata. No editing or remote access was added.

## Git checkpoint

Repository-local identity: `eswarb-dev <eswarbalu28@gmail.com>`.

Phase 3.5 checkpoint SHA: `49b9fa763d1c88a3004d45944b6b16ef42b0b832`. The working tree is clean after the checkpoint.

