# AE-MCP Phase 5.4 Report — Mutation Target Identity

## Certification status

**Live mutation certification pending fresh owner authorization.** This phase
performed read-only inspection of the existing disposable project and offline
transport hardening only. No existing composition or layer was repaired,
renamed, deleted, or otherwise modified.

## Read-only live evidence

- Open project: `D:\AE Projects\ae-mcp-write-test.aep`
- Runtime generation: `jsx-1798728086966`
- AE version: `16.1.1x4`
- Runtime status: `running`
- Callback count at inspection: `3564`
- Composition: `MCP_Certification_Comp`, ID `1`, 1920x1080, 60 FPS, 10s
- Current layers: `MCP_Solid` (ID/index `1/1`) and `MCP_Title` (ID/index `2/2`)
- The prior null layer is absent, as reported in Phase 5.3.

Saved-file hashes:

- Protected `mcp-test.aep`: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`
- Disposable AEP: `B2AC9F21D29A92A6747883A81937CA0F23BA69DD85B1239E9E0F64DC017C7981`

Both remain unchanged. Saved-file hashes do not prove that unsaved in-memory
state is unchanged.

## Root cause and fixes

AE 16.1.1 does not provide a stable layer ID in this runtime, so the JSX
fallback is `layer.index`. Insertion changes that value. Phase 5.3 also showed
that create response IDs were not copied into typed affected-ID fields, and
the probe consequently used a stale ambiguous target.

Phase 5.4 now:

- requires fresh expected source type and source name metadata for rename and
  delete;
- verifies composition, layer ID, current index, unique name, source type, and
  source name in `findMutationLayer`;
- promotes response metadata IDs into typed affected IDs;
- fails a completed mutation closed with `missing_affected_id` or
  `conflicting_affected_id` instead of returning an untrusted success;
- adds regression coverage for missing/conflicting IDs and updates the tool
  contract documentation.

The corrected repository JSX is not installed automatically:

- Repository JSX SHA-256: `DC59C8B041B151AFFEF8F07CE417C8CA1BC17E40B07A56FAB40DBCC3B52EABBB`
- Installed JSX SHA-256: `5C2E0AB70BC1E21CA95CD0F3F4569C1F484B2748A29CFC3BDE4D80AFC6401B06`

## Regression and build results

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 27 tests
- `cargo build --release`: passed
- Live mutation tests: skipped pending fresh authorization and bridge refresh
- Live read-only inspection: passed

## Fresh authorization and live procedure

The prior authorization is not reused. The owner must explicitly authorize a
new sequence against exactly `D:\AE Projects\ae-mcp-write-test.aep`, then
manually refresh the bridge:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Restart After Effects through its normal UI workflow, verify the installed JSX
hash equals the repository hash above, and start one MCP process with:

```powershell
$env:AE_MCP_WRITE_ENABLED = "1"
$env:AE_MCP_WRITE_PROJECT_PATH = "D:\AE Projects\ae-mcp-write-test.aep"
```

Before rename/delete, obtain a fresh read-only layer listing and pass the
current ID, index, name, source type, and source name for the intended layer.
Do not reuse a create-time index or ID after inserting another layer. Stop on
any mismatch, missing/conflicting ID, partial result, uncertainty, or stale
heartbeat. Leave saving to the owner.

## Limitations and readiness

No new live mutation sequence was authorized in this phase, so final
create-text-solid-null-rename-delete certification remains pending. The
protected project was not modified. Phase 6 is not ready until the refreshed
bridge passes a fresh owner-authorized sequence with all six operations and
read-only verification that only the intended text layer is renamed/deleted.

## Git checkpoint

The implementation, documentation, tests, and this report are included in the
checkpoint commit recorded in the final execution summary.
