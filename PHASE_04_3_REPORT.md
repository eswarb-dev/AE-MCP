# AE-MCP Phase 4.3 Report — Selection Reliability

## Outcome

The selection failure was not heartbeat loss. A raw typed mailbox response completed successfully, but the JSX returned a selected project item with `index:null`; Rust rejected the response as `invalid type: null, expected u32`. The Rust selection method then discarded that decode error and returned the misleading detail `No fresh heartbeat is available`.

The repository fix is complete and tested. The corrected JSX is not installed, so final live certification of the fix is pending owner refresh.

## Evidence and root cause

The raw response for a read-only `get_selection` request was:

- `outcome`: `completed`
- `runtime_generation`: `jsx-1798724854824`
- `active_composition_id`: `2`
- `selected_layers`: `[]`
- `selected_project_items[0]`: item ID `2`, `item_type: "folder"`, `parent_folder_id: 0`, `index: null`
- `host_received_unix_ms`: `1798725912458`
- `host_completed_unix_ms`: `1798725912460`

Thus the request was picked up, executed, and published. The failure was response schema incompatibility, not stale heartbeat, UUID correlation, cancellation, or runtime generation mismatch. The inconsistent item type was also normalized by resolving the selected item against `app.project.item(i)` by stable item ID.

## Fixes

- Rust `SelectionInfo` now exposes optional `error_code`.
- Rust distinguishes:
  - `bridge_unavailable` when the pre-request heartbeat is stale;
  - mailbox outcome/timeout details when execution or publication fails;
  - `invalid_response` with the serde error when a completed response cannot decode;
  - valid empty selection when AE returns `error_code:null` and empty arrays.
- JSX selection handling resolves each selected project item by ID, derives its type from the resolved project item, and supplies a numeric project index.
- Missing active composition remains explicit as `active_composition_id:null`.
- Existing 250 ms mailbox polling, 1000 ms heartbeat throttle, lifecycle state, bounded deadlines, single-flight, ES3 codec, generation checks, cancellation, and no automatic replay remain unchanged.

## Tests

Added regression coverage for:

- valid empty selection versus unavailable selection;
- explicit null active composition and error fields;
- selection handler serialization;
- lifecycle/stalled runtime behavior;
- stale generation and partial publication behavior already present.

Validation:

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 22 tests
- `cargo build --release`: passed

## Live evidence before refresh

The currently installed bridge is the Phase 4.2 bridge, not the corrected repository source. Against it, Phase 4.2 already verified:

- fresh 60-second heartbeat stability: 60/60 samples, one generation, maximum age 1126 ms;
- composition ID `2` and layer ID `1` from live responses;
- live application, project, composition, layer, transform, and project-item reads;
- selection request execution and publication, with the schema failure described above;
- successful composition-read sample of 15/15, p50 `266.0 ms`, p95/p99 `332.4 ms`.

Those values are historical pre-fix evidence. The corrected 11-tool live certification and corrected selection result remain pending.

## Hashes and project integrity

- Baseline repository bridge hash: `82484FE63D43B2C71A2CDE138715A74219D43350328EAACDC9A179B265029910`
- Corrected repository bridge hash: `2462B840E1A13F740EB40B09291248B857ACA59F6541B3D960F20B9C5A06D0F3`
- Installed bridge hash: `2C95EE5CED876C99271FB455C23DBEED43F22670050FBA932788F1FAAF7029ED`
- AEP SHA-256 before/after: `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`

No save, edit, render, import, close, or project overwrite occurred.

## Manual refresh required

Because the JSX changed, the owner must refresh it before final live certification:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Restart After Effects through its normal UI workflow, keep scripting permissions enabled, and verify the installed hash equals:

`2462B840E1A13F740EB40B09291248B857ACA59F6541B3D960F20B9C5A06D0F3`

Then wait for a 60-second advancing heartbeat window and rerun all 11 MCP tools. A valid empty selection must have `active_composition_id:null`, empty arrays, and `error_code:null`; stale/unavailable responses must carry a non-null error code and must not be reported as empty selection.

## Phase 5 readiness

Selection reliability is fixed in source and covered by tests. Phase 5 readiness is pending the owner refresh and one final live 11-tool run against the corrected hash. No editing, rendering, arbitrary JSX, or remote endpoint was added.

## Git checkpoint

This report is committed locally with an accurate Phase 4.3 message. Nothing was pushed.
