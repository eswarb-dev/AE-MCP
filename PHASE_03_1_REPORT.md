# AE-MCP Phase 3.1 report

## Root cause

The reported AE error was exact and reproducible by source inspection: line 38 of the project-owned bridge was:

`timestamp:new Date().toISOString()`

After Effects 16.1.1’s legacy ExtendScript engine does not provide `Date.prototype.toISOString`. The failure occurred during heartbeat generation, before request processing and before a heartbeat could be published. The same source was installed at `D:\After Effects\App\Ae\Scripts\Startup\AE-MCP-Startup.jsx`.

## Compatibility fix

The bridge now writes `new Date().getTime()` as numeric Unix epoch milliseconds. Rust `Heartbeat.timestamp` and freshness checks use the same numeric representation, preserving age semantics without ISO parsing or modern Date APIs. The JSX audit found no `let`, `const`, arrow functions, template literals, optional chaining, nullish coalescing, `includes`, `map`, `filter`, `Object.keys`, or `toISOString` usage. Native `JSON.parse`/`JSON.stringify` are guarded; if native JSON is unavailable, the bridge fails closed without a modal alert rather than executing a fallback evaluator.

The scheduler now has a global active-runtime guard to prevent duplicate scheduled tasks, stores the task ID, and exposes a project-owned stop callback using `app.cancelTask`. It retains the typed operation allowlist, atomic mailbox publication, runtime generation, and read-only behavior.

## Installed bridge verification

- AE executable: `D:\After Effects\App\Ae\AfterFX.exe`.
- Installed version: `16.1.1`.
- The installer dry-run ran before refresh.
- The existing project-owned bridge was removed and reinstalled only through the reversible scripts; no unrelated Adobe script was overwritten.
- Final installed/repository bridge SHA-256: `D800BF0B57FE66CBDFDCB1D913FB467A947587AF30EBF736AC05163DD7BB2BF1`.
- Preference evidence: `PREF_SCRIPTING_FILE_NETWORK_SECURITY = 1`.

## Live certification status

The test project exists at `D:\AE Projects\mcp-test.aep`. AfterFX.exe was running and responding, but no fresh heartbeat appeared after the one supported `AfterFX.exe -r` bootstrap attempt. No further bootstrap attempts were made. The current process identity changed during that attempt; the agent did not force-close AE or issue any project write. The exact remaining blocker is that the current AE session has not loaded the refreshed Startup JSX. An owner-controlled restart of AE with the disposable test project open is required before live heartbeat, mailbox, project identity, composition, layer, transform, selection, and latency evidence can be certified.

The real MCP probe still passed initialization, discovery, and all 11 structured tools. Without a heartbeat, it correctly returned `bridge_connected=false` and did not fabricate project results.

## Project integrity

`D:\AE Projects\mcp-test.aep` was hashed immediately before and after the bridge refresh:

- Before: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`
- After: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`

The project remained unchanged. AE-MCP did not save, close, rename, relocate, render, upload, or modify it.

## Tests

- Rust tests: 14 passed, 0 failed.
- Covered numeric timestamp/JSON interoperability, missing `toISOString` regression, legacy-source syntax audit, duplicate scheduler marker, stale timestamps/generations, duplicate names/IDs, invalid pages, unsupported transforms, queue overflow, partial files, and deadline uncertainty.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: passed.
- `cargo build --release`: passed.
- MCP initialization/discovery/tool invocation probe: passed independently of live host.
- Live AE smoke test: blocked by the not-loaded startup runtime; no mock result is reported as live.

## Performance

No new live latency figures are claimed. Phase 2 release measurements remain: initialization approximately 10.53 ms, memory approximately 6.65 MB at initialization, and idle CPU approximately 0% over the bounded sample. Live bridge p50/p95/p99 and host read latency require the owner-controlled restart.

## Recovery

1. Ensure the disposable test project is open in AE.
2. Verify `Edit > Preferences > Scripting & Expressions > Allow Scripts to Write Files and Access Network`.
3. Restart AE once under owner control.
4. Run `scripts\doctor.ps1` and the MCP smoke probe.
5. Confirm a fresh numeric timestamp and new runtime generation before reading project data.
6. If stale, do not replay `outcome_unknown` requests; inspect the mailbox and use the reversible uninstall script if necessary.

## Phase 4 readiness

Phase 4 is not ready for live-dependent work until the restart and all 11 live read-only calls succeed with actual IDs and metadata. Editing, keyframes, effects, expressions, rendering, arbitrary JSX, remote HTTP/tunnels, and autonomous editing remain out of scope.

## Git checkpoint

Repository-local identity: `eswarb-dev <eswarbalu28@gmail.com>`.

Required commit message: `fix: resolve legacy ExtendScript compatibility and certify AE bridge`.

Phase 3.1 checkpoint SHA: `731769809043ab7ad990347fc1be46b84aa0fd80`. A final documentation-only update records this SHA; the working tree is clean afterward.

