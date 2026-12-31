# AE-MCP Phase 3.3 report

## Conclusion

No project-mutation path was found in the project-owned Rust, JSX, or PowerShell implementation. Phase 3.3 therefore makes no automatic undo, deletion, or project repair. The reported unexpected composition cannot be attributed to AE-MCP from the available evidence.

## Source audit

The project-owned source was searched for:

`items.addComp`, `layers.add*`, `app.newProject`, `app.open`, `app.executeCommand`, `app.project.save`, `project.close`, `importFile`, `renderQueue`, and related add/save/render calls.

The only matching file operations are mailbox/diagnostic file reads, writes, closes, renames, and removal of temporary request/cancel files. The JSX host path only reads `app.project`, compositions, layers, transforms, selection, and project-item metadata. It does not call any item/layer creation API, open/save/close API, command execution API, import API, or render API. The PowerShell scripts only build, inspect, install, uninstall the project-owned startup file, and run diagnostics; they do not open or modify AEP files.

The Rust `Operation` enum contains only the nine read-only operations used by the 11 MCP tools. A new regression test verifies that the source and serialized operation allowlist exclude mutation entrypoints.

## Evidence and limits

- Current test project: `D:\AE Projects\mcp-test.aep`.
- Current saved AEP SHA-256: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`.
- The hash matches the before/after hashes recorded in Phase 3.2.
- No project file was created, modified, saved, closed, renamed, relocated, rendered, or overwritten by AE-MCP during this investigation.
- The saved-file hash cannot detect an unsaved in-memory composition created by another script, user action, plugin, or AE session state. AE-MCP has no evidence that such a composition was created and does not claim that it was not created in memory.
- No screenshot file was present in the workspace; previous Phase 3/3.1/3.2 reports were used as the available prior evidence.

## Bridge loading investigation

- Installed startup path: `D:\After Effects\App\Ae\Scripts\Startup\AE-MCP-Startup.jsx`.
- Installed/repository SHA-256: `D800BF0B57FE66CBDFDCB1D913FB467A947587AF30EBF736AC05163DD7BB2BF1`.
- AfterFX.exe: version `16.1.1`, currently running and responding.
- The current process start was after the installed bridge timestamp, but no heartbeat appeared.
- The mailbox directories exist under `D:\SIH\_tmp\ae-mcp`; no live heartbeat, request, or response evidence exists.
- No additional JSX was dispatched in this phase and no `AfterFX.exe -r` invocation was made.
- No process was force-closed and the current AE session was preserved.

The earlier Phase 3.2 bounded diagnostic also produced no diagnostic file. This isolates the remaining issue to AE-side script loading/dispatch or an AE error before the first diagnostic write, but does not identify a new failing expression. The prior verified `toISOString` defect remains fixed.

## Regression tests and validation

- Rust tests: 15 passed, 0 failed.
- New test: read-only dispatch allowlist excludes mutation entrypoints.
- Existing tests cover timestamp compatibility, stale generations, duplicate names/IDs, invalid pages, unsupported transforms, partial files, queue overflow, duplicate retention, and deadline uncertainty.
- `cargo fmt --all -- --check`: passed after formatting.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: passed.
- `cargo build --release`: passed.
- Mock/stdio MCP validation remains available, but no live MCP calls were made in Phase 3.3 by design.

## Safe live-validation procedure

Do not launch another `AfterFX.exe -r` or dispatch more JSX automatically. With the owner present in AE:

1. Preserve the current session and confirm the disposable test project is the active project.
2. Use `File > Scripts > Run Script File...` to run `E:\Projects\Eswar\ae-mcp\bridge\extendscript\ae-mcp-diagnostic.jsx` once.
3. Inspect `%TEMP%\ae-mcp\diagnostic.txt`; it reports initialization, file write, numeric Date support, native JSON, project access, composition scan, and one non-repeating schedule callback.
4. If the diagnostic succeeds, run the project-owned startup bridge once through the same menu, then run the MCP probe and compare the AEP hash again.
5. If AE reports an error, record its exact file and line. Do not undo or delete any composition automatically.

## Phase 4 readiness

Phase 4 remains blocked on live bridge certification. The read-only mutation boundary is now regression-tested, but live heartbeat, runtime generation, project identity, request/response evidence, actual composition metadata, and in-memory state remain uncertified.

## Git

Repository-local identity: `eswarb-dev <eswarbalu28@gmail.com>`.

Phase 3.3 checkpoint SHA: `924f490ba92f2c5f4a00662b40a337dcde599d86`. The working tree is clean after the checkpoint.

