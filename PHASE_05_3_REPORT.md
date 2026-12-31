# AE-MCP Phase 5.3 Report — Authorized Live Mutation Certification

## Certification status

**Partial; stopped safely.** Owner authorization was explicit and limited to
`D:\AE Projects\ae-mcp-write-test.aep`. The composition, text, solid, and null
operations completed, but a client-side ID propagation defect caused rename and
delete to target the newly inserted null layer rather than the requested text
layer. The stop condition fired immediately after verification detected the
mismatch. No further mutations were issued and the project was not saved.

## Preflight evidence

- Repository: `E:\Projects\Eswar\ae-mcp`
- Branch: `main`
- Remote: `https://github.com/eswarb-dev/AE-MCP.git`
- Identity: `eswarb-dev <eswarb-dev>` / `eswarbalu28@gmail.com`
- Repository JSX SHA-256: `5C2E0AB70BC1E21CA95CD0F3F4569C1F484B2748A29CFC3BDE4D80AFC6401B06`
- Installed JSX SHA-256: `5C2E0AB70BC1E21CA95CD0F3F4569C1F484B2748A29CFC3BDE4D80AFC6401B06`
- AE process/version: `AfterFX.exe`, `16.1.1`
- Runtime generation: `jsx-1798728086966`
- Heartbeat: fresh during observed calls; callback count advanced from `1096`
  to `2216`; scheduler interval `250 ms`
- Read-only stability window: 60 seconds, 12 samples; callback count advanced
  from `2692` to `2884`, runtime generation stayed `jsx-1798728086966`, and
  runtime status stayed `running`; heartbeat age remained below approximately
  `1.2 s` at each sample.
- Open project: `D:\AE Projects\ae-mcp-write-test.aep`
- Disposable saved-file SHA-256 before/after: unchanged at
  `B2AC9F21D29A92A6747883A81937CA0F23BA69DD85B1239E9E0F64DC017C7981`
- Protected AEP SHA-256 before/after: unchanged at
  `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`

## Live mutation results

All successful mutations returned `outcome=completed`, with no uncertain or
partial host outcomes. Latencies are end-to-end stdio/MCP-to-response samples.

| Tool | Request ID | Outcome | Host result | Latency |
|---|---|---|---|---:|
| `ae_create_composition` | `e7ec05c0-7274-49cc-b097-c72f111506c6` | completed | Composition ID `1`, `MCP_Certification_Comp`, 1920x1080, 60 FPS, 10s; completed steps recorded | not captured by probe helper |
| `ae_create_text_layer` | `a4742e0d-5531-4820-89c4-04cedfc291ab` | completed | Layer ID `1`, `MCP_Title`; completed steps recorded | 349.5 ms |
| `ae_create_solid_layer` | `8fe79d31-ec33-4057-b4ab-77ae59209d5d` | completed | Layer ID `1`, `MCP_Solid`, 1920x1080, 10s | 258.3 ms |
| `ae_create_null_layer` | `59c0a9df-06a8-46b3-9339-c99345eb7587` | completed | Layer ID `1`, `MCP_Null`; completed steps recorded | 251.7 ms |
| `ae_rename_layer` | `98c94684-2736-41e1-b130-2af5c6650d47` | completed | Renamed `MCP_Null` to `MCP_Title_Renamed` | 278.2 ms |
| `ae_delete_layer` | `d49bf009-06db-430b-89f5-496e5ada5dfb` | completed | Deleted `MCP_Title_Renamed` (the null layer) | 279.0 ms |

The composition was verified read-only as ID `1`, 1920x1080, 60 FPS, 10s.
The final read-only layer listing contains exactly two layers: `MCP_Solid`
(ID/index `1/1`) and `MCP_Title` (ID/index `2/2`). The intended text layer
remained; the null layer was the one renamed and deleted.

## Root cause and fix

Rust validated the write guard but omitted `project_path` and `authorization`
from the mailbox payload. This was fixed before live mutation execution and
validated by 26 tests.

The live probe then exposed a second defect: create mutation responses placed
host IDs only in `metadata`, while typed `affected_*_id` fields remained null.
With AE 16.1.1's index fallback, newly inserted layers changed indices; the
probe used a stale ambiguous ID and selected the null layer. The Rust wrapper
now promotes IDs from response metadata into `affected_composition_id` and
`affected_layer_id`. No further live mutation was attempted after this finding.

## Validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 26 tests
- `cargo build --release`: passed
- Offline regression coverage includes write-guard propagation, affected-ID
  propagation, marker safety, duplicate delivery, stale generations, partial
  outcomes, target identity, authorization, and delete confirmation.

## Safety and limitations

- No save, close, render, import, manual JSX dispatch, or restart occurred.
- Write environment variables were scoped to each MCP process and not persisted.
- Saved-file hashes cannot prove that unsaved in-memory AE state is unchanged.
- The disposable project is intentionally left open and unsaved for owner
  review. Do not manually replay the completed request IDs.
- The six-operation sequence is not fully certified because the intended text
  rename/delete was not performed. No automatic repair was attempted.

## Phase 6 readiness

Not ready for broader mutation certification. After reviewing the unsaved
disposable project, rebuild the MCP process with the ID propagation fix and run
a new owner-authorized sequence using fresh IDs and current name/index metadata.
The protected project remains excluded.

## Git checkpoint

The implementation fix, regression test, and this report are included in the
checkpoint commit recorded in the final execution summary.
