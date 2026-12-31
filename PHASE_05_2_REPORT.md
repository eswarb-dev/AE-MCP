# AE-MCP Phase 5.2 Report — Mutation Recovery Hardening

## Outcome

Mutation recovery is hardened and validated offline. No live write was performed: no owner-authorized disposable AEP was supplied, and `D:\AE Projects\mcp-test.aep` remained protected. The existing 17-tool surface and write-disabled default are preserved.

## Verified defects and fixes

### Durable execution markers

The previous marker path treated every existing-marker read failure as equivalent to a missing marker. The JSX now classifies marker state as:

- missing: safe to begin a new request;
- malformed: existing marker cannot be parsed; return `outcome_unknown` and do not execute;
- unreadable: file exists but cannot be opened/read; fail closed;
- oversized: exceeds the bounded envelope size; fail closed;
- incomplete: object/lifecycle/response fields are missing; fail closed;
- identity mismatch: request ID, operation, or runtime generation differs; fail closed;
- valid started/finished marker: reuse the correlated response or surface uncertainty without re-execution.

Mutation processing writes a started marker before host execution, finalizes it with the response after execution, and writes the MCP result separately. If result publication fails, the request remains for republishing and the durable response marker prevents the host mutation from executing again. If finished-marker publication fails after host execution, the response is `outcome_unknown` with `execution_tracking_failed`; it is never replayed automatically.

Filesystem publication uses temporary files and rename, but does not call an OS-level fsync. A machine, volume, or filesystem failure can therefore lose both marker and response durability. Durable markers are intentionally retained to prevent old UUID replay; manual cleanup is an owner recovery action after confirming no uncertain mutation remains. The normal in-memory result retention remains bounded.

### Target identity

Rename and delete now require `expected_name` and `expected_index` in addition to composition/layer IDs. The JSX mutation resolver requires exactly one layer with the expected name, matching current index, and matching numeric fallback/native ID. Duplicate names and reordered/ambiguous targets return `ambiguous_layer_target` or `target_mismatch`; no mutation is attempted. This is deliberately fail-closed for AE 16.1.1 fallback IDs.

### Partial results

Mutation handlers record completed steps and affected IDs. Text-layer position/font failures after creation now raise a partial result with the created layer ID and completed steps rather than claiming full success. Composition creation before a later background-color failure likewise reports partial completion. A failure before host mutation begins remains rejected or outcome-unknown according to the durable execution state.

## Tests and validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 25 tests
- `cargo build --release`: passed
- Regression coverage includes malformed/oversized/incomplete marker source paths, identity checks, publication failure handling, duplicate delivery protection, stale generation, partial results, duplicate-name target rejection, layer-index expectations, authorization/parameter validation, delete confirmation, and queue/timeout behavior.
- Live write tests: pending; no authorized disposable project was assumed or created.
- Live read-only evidence: remains certified from Phase 4.3; no write was enabled during Phase 5.2.

## Hashes and project integrity

- Repository bridge SHA-256: `5C2E0AB70BC1E21CA95CD0F3F4569C1F484B2748A29CFC3BDE4D80AFC6401B06`
- Installed bridge SHA-256 during this phase: `2462B840E1A13F740EB40B09291248B857ACA59F6541B3D960F20B9C5A06D0F3`
- Protected AEP SHA-256: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`

The AEP was not saved, edited, rendered, imported, closed, or overwritten. No AEP, footage, credential, log, or IPC file was added to Git.

## Manual refresh and disposable setup

The installed bridge must be refreshed before mutation testing:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Restart After Effects through its normal UI workflow and verify the installed hash equals the repository hash from `Get-FileHash bridge\extendscript\ae-mcp-startup.jsx`. Keep `AE_MCP_WRITE_ENABLED` unset for normal use.

For an owner-authorized disposable project only:

1. Create/save `D:\AE Projects\ae-mcp-write-test.aep` manually in After Effects, or open an owner-provided disposable AEP.
2. Confirm the path is not `D:\AE Projects\mcp-test.aep` and that no private footage needs to be preserved.
3. Start the MCP process with `AE_MCP_WRITE_ENABLED=1`, `AE_MCP_WRITE_PROJECT_PATH=D:\AE Projects\ae-mcp-write-test.aep`, and the normal AE root/bridge directory settings.
4. Verify a fresh heartbeat reports exactly that disposable path before issuing any mutation.
5. Create one composition, then text/solid/null layers; verify each through read-only tools.
6. Rename/delete only a newly created layer with returned IDs, expected name/index, and explicit delete confirmation.
7. Stop immediately on any partial result, `outcome_unknown`, marker/publication failure, stale runtime, or target mismatch. Leave saving to the owner.

No live write is authorized by this report.

## Remaining limitations

- No rollback is attempted after partial or uncertain mutation.
- Durable markers are retained to prevent UUID replay and require deliberate owner cleanup; automatic cleanup could re-enable duplicate writes.
- ExtendScript/AE host crashes can occur after mutation and before marker publication; the result remains uncertain.
- Layer-index fallback cannot provide a globally stable identity after reordering; the new unique-name/index checks reject ambiguous cases.
- Live mutation latency and host execution timing are not measured.

## Phase 6 readiness

The mutation protocol is ready for controlled owner-authorized disposable-project certification. Phase 6 should wait for that live write run and must not add keyframes, effects, expressions, rendering, arbitrary JSX, remote tunnels, or autonomous editing.

## Git checkpoint

The Phase 5.2 commit and remote verification are recorded in the final execution summary after validation. This report does not authorize live mutation testing.
