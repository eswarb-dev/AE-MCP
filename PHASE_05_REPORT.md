# AE-MCP Phase 5 Report — Controlled Composition and Layer Creation

## Scope and outcome

Phase 5 adds six typed mutation tools while preserving the 11 certified read-only tools. Mutations are disabled by default and protected by independent Rust and JSX gates. No live write was attempted because no owner-authorized disposable project was supplied; `D:\AE Projects\mcp-test.aep` remains protected.

Implemented tools:

- `ae_create_composition`
- `ae_create_text_layer`
- `ae_create_solid_layer`
- `ae_create_null_layer`
- `ae_rename_layer`
- `ae_delete_layer`

## Write authorization model

A write reaches the mailbox only when all Rust checks pass:

1. `AE_MCP_WRITE_ENABLED` is `1`, `true`, or `yes`.
2. `AE_MCP_WRITE_PROJECT_PATH` is configured.
3. The configured write path is not the protected `D:\AE Projects\mcp-test.aep`.
4. The MCP input `project_path` matches the configured path.
5. The MCP input `authorization` equals `AE_MCP_WRITE_AUTHORIZED`.
6. A fresh heartbeat confirms that the open AE project matches the configured path.
7. Typed parameters pass bounded Rust validation.

The JSX repeats authorization and project identity checks, validates operation-specific values, and exposes only the six explicit mutation branches. No arbitrary JSX, shell command, expression, render, import, or command execution is accepted. Mutations use `app.beginUndoGroup`/`app.endUndoGroup` cleanup, but an undo group is not claimed to be transactional rollback.

`ae_delete_layer` additionally requires an explicit target composition ID, layer ID, `confirmation=DELETE_LAYER`, and `expected_name` matching the current layer. It rejects missing IDs, stale target names, and mismatched compositions. A timed-out mutation remains `outcome_unknown` and is never automatically replayed.

## Results and tests

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 24 tests
- `cargo build --release`: passed
- Actual MCP initialization/tools list: passed; 17 tools exposed (11 read-only + 6 controlled write)
- Actual MCP write probe with write mode disabled: passed safely; `ae_create_composition` returned `outcome=rejected`, `error_code=write_disabled`, and created no mailbox mutation request.
- Live read regression: 10/10 `ae_get_composition_info` calls succeeded; p50 `250.1 ms`, p95/p99 `341.7 ms`.
- Live write tests: skipped, owner authorization and disposable project were not available.

Offline coverage includes disabled write mode, invalid parameters, operation allowlist, protected/arbitrary execution exclusion, delete confirmation, project path normalization, duplicate requests, stale generations, timeout-before/during execution behavior, late/partial responses, queue overflow, lifecycle stalls, and read-only selection compatibility. Host mutation behavior is not claimed from mocks.

## Live versus mock evidence

The live test project was used only for read-only regression checks. No composition, layer, rename, delete, save, render, import, or project change was performed. The prior Phase 4.3 live evidence remains valid for all 11 read-only tools. Mutation paths were exercised only through Rust validation and a write-disabled MCP rejection.

## Performance

- Read-only regression sample: 10 serialized live composition-info calls, 10 successes, 0 failures.
- Latencies in ms: `60.7, 267.9, 262.8, 341.7, 247.7, 329.3, 249.4, 248.8, 330.5, 250.1`.
- p50: `250.1 ms`.
- p95/p99: `341.7 ms`.
- Write round-trip: not measured because write mode was intentionally disabled.
- Heartbeat and memory: prior certified heartbeat stability remains 60/60; no write soak was run. No mutation-specific memory claim is made.

## Safety and limitations

- No disposable write project was created automatically.
- No live mutation was attempted against the protected test project.
- Layer-index fallbacks are checked against current composition state, but IDs can still become stale after edits; callers must treat mismatches as rejection.
- Undo groups improve history cleanup but do not provide rollback after a host crash or uncertain completion.
- A write that times out after execution starts may have changed the disposable project; do not replay it automatically. Inspect the project manually and use the request ID/result state.
- The installed bridge must be refreshed before mutation tools are available in AE.

## Manual bridge refresh

The repository JSX changed. With no MCP client running, the owner should perform the normal project-owned refresh:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Then restart After Effects through its normal UI workflow, keep scripting permissions enabled, and verify the installed bridge SHA-256 equals the repository hash reported after commit. Keep `AE_MCP_WRITE_ENABLED` unset for read-only use. For authorized disposable testing only, set `AE_MCP_WRITE_ENABLED=1` and `AE_MCP_WRITE_PROJECT_PATH` to the disposable AEP path in the MCP process environment; never set it to `D:\AE Projects\mcp-test.aep`.

## Project integrity

The protected AEP was not modified. Its recorded SHA-256 before and after Phase 5 checks is `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`.

## Phase 6 readiness

Phase 6 may plan further controlled features only after owner-authorized disposable-project mutation tests certify create, rename, and confirmed delete behavior. Keyframes, effects, expressions, rendering, arbitrary JSX, tunnels, and autonomous editing remain out of scope.

## Git and push

The report and implementation are committed locally with a descriptive Phase 5 commit. The final execution summary records the local SHA, remote SHA, commit URL, and push status. No force-push or history rewrite is used.
