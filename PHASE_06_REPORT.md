# AE-MCP Phase 6 Report — Controlled Composition Editing and Animation

## Outcome

Phase 6 implementation is complete and validated offline. Five typed tools
were added, preserving the existing 17 tools and expanding the catalog to 22:

- `ae_update_composition_settings`
- `ae_set_layer_timing`
- `ae_set_layer_transform`
- `ae_set_keyframes`
- `ae_get_property_keyframes`

No Phase 6 mutation was dispatched and no AEP was saved, rendered, closed, or
modified during this phase. Live write certification remains pending fresh
owner authorization.

## Implementation

Composition settings accept bounded dimensions, duration, and frame rate.
Layer timing accepts bounded in-point, out-point, and start-time changes with
ordering checks. Transform writes explicitly select 2D or 3D mode and allow
only position, scale, rotation, and opacity.

Keyframe writes accept only the same four properties, strictly increasing
timestamps, bounded arrays of at most 100 keyframes, dimension-checked numeric
values, and `linear` or `hold` interpolation. Keyframe inspection returns
bounded time/value/interpolation metadata. Expressions, arbitrary property
paths, arbitrary JSX, rendering, and unrestricted property writes are not
exposed.

Every layer write requires fresh composition/layer IDs, current name/index,
source type, and source name. AE 16.1.1 index fallback is treated as
non-stable; ambiguous or changed identity is rejected. Completed responses
with missing or conflicting affected IDs fail closed rather than claiming
trusted success. Existing single-flight, authorization, durable markers,
partial/outcome-unknown reporting, and no-replay behavior remain in force.

## Validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 28 tests
- `cargo build --release`: passed
- Real stdio MCP initialization and `tools/list`: passed
- Discovered tools: 22
- Read-only MCP probe: passed for ping, connection status, project info,
  composition listing, project-item listing, and selection
- Live Phase 6 mutation tests: not run; no fresh owner write authorization was
  supplied and the new bridge source is not installed in AE

## Live read-only evidence

The existing bridge heartbeat was fresh and running with runtime generation
`jsx-1798728086966`. The live project was
`D:\AE Projects\ae-mcp-write-test.aep`. The read-only probe reported the
existing Phase 5.4 compositions and layers and returned a valid empty
selection. No mutation tool was called.

## Bridge hashes and refresh

- Repository Phase 6 JSX SHA-256:
  `454EC23D3581B5585BD5ED979CE519A269A0E26425EFFB4EDBCFF079F63AEF53`
- Installed JSX SHA-256 before refresh:
  `DC59C8B041B151AFFEF8F07CE417C8CA1BC17E40B07A56FAB40DBCC3B52EABBB`

The installed bridge must be refreshed manually before any Phase 6 host
operation:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Restart After Effects through the owner's normal UI workflow, verify the
installed hash equals the repository hash, wait for a fresh heartbeat, and
start a write-enabled MCP process only for an explicitly authorized disposable
project. Never use `D:\AE Projects\mcp-test.aep`.

## Project safety

The protected project remains unchanged at SHA-256
`D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`.
The disposable project's saved-file hash remains
`B2AC9F21D29A92A6747883A81937CA0F23BA69DD85B1239E9E0F64DC017C7981`.
Saved hashes do not establish that unsaved in-memory state is unchanged.

## Limitations and readiness

The new JSX has not been live-certified in AE 16.1.1. Host-specific property
availability, interpolation behavior, partial property application, and
keyframe inspection require a future owner-authorized disposable-project run.
Phase 6 is implementation-ready but live-write-certified status is pending.
