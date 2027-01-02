# AE-MCP Phase 6.1 Live Animation Certification Report

## Certification status

**Live sequence passed.** One new composition and one new text layer were
created in the explicitly authorized disposable project. Composition settings,
layer timing, 2D transforms, linear position keyframes, and hold opacity
keyframes all completed and were independently read back. No existing object
was modified and no AEP was saved.

## Preflight

- Repository: `E:\Projects\Eswar\ae-mcp`
- Branch: `main`
- Repository/installed JSX SHA-256:
  `454EC23D3581B5585BD5ED979CE519A269A0E26425EFFB4EDBCFF079F63AEF53`
- AE version: `16.1.1x4`
- Runtime generation during execution: `jsx-1798731724353`
- Authorized project path: `D:\AE Projects\ae-mcp-write-test.aep`
- Tool discovery: 22 tools
- Existing baseline composition before the sequence: ID `1`,
  `MCP_Phase6_Comp_20261231`, 1280x720, 8 seconds, 30 FPS

The protected project hash before/after was
`D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`.
The disposable saved-file hash before/after was
`B2AC9F21D29A92A6747883A81937CA0F23BA69DD85B1239E9E0F64DC017C7981`.

## Live operation results

| Tool | Request ID | Outcome | Affected IDs | Latency | Readback |
|---|---|---|---|---:|---|
| `ae_create_composition` | `98c0eb0f-a6b9-4008-a706-471b887a8633` | completed | composition `13` | 347.1 ms | ID 13, 1920x1080, 60 FPS, 10s |
| `ae_update_composition_settings` | `71f6b958-d925-4229-8299-0c7bd5c24477` | completed | composition `13` | 281.9 ms | 1280x720, 30 FPS, 8s |
| `ae_create_text_layer` | `b1140760-0386-4920-a522-178e5fa8f3ea` | completed | composition `13`, layer `1` | 334.7 ms | text layer identity matched |
| `ae_set_layer_timing` | `974bb9fc-d0fd-4fc4-a12e-81049d705165` | completed | composition `13`, layer `1` | 280.0 ms | start `0.5`, in `1.0`, out `7.0` |
| `ae_set_layer_transform` | `a9e6fcdb-7456-45c8-a474-c2f39f472278` | completed | composition `13`, layer `1` | 297.8 ms | position `[640,360,0]`, scale `[80,80,100]`, rotation `15`, opacity `85` |
| `ae_set_keyframes` linear | `56335612-38a7-4d2e-afb7-273ca08b0dc1` | completed | composition `13`, layer `1` | 277.1 ms | position keys at 0/4 seconds, linear/linear readback |
| `ae_set_keyframes` hold | `9386bd71-11c3-4218-a831-bd066aef59fc` | completed | composition `13`, layer `1` | 274.6 ms | opacity keys 100/50 at 0/4 seconds, hold/hold readback |

Final new composition state:

- ID `13`, `MCP_Phase61_Comp_20261231`
- 1280x720, 30 FPS, 8 seconds
- One layer: ID/index `1/1`, `MCP_Phase61_Text_20261231`
- No partial or `outcome_unknown` result occurred

## Heartbeat and lifecycle

During preflight and execution the heartbeat was fresh, runtime status was
`running`, and callback count advanced from `1345`. The write-enabled MCP
process exited after testing, so write authorization was not left active.

The later post-test observation found the heartbeat stale with the same
generation and callback count `1497`; AE's scheduler was no longer advancing.
No recovery, replay, or additional write was attempted. This is a post-test
lifecycle limitation and does not invalidate the completed responses captured
while the runtime was fresh.

## Validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 28 tests
- `cargo build --release`: passed
- MCP discovery: 22 tools
- Read-only verification: passed for composition settings, layer timing,
  transform values, both interpolation modes, and final layer state

## Limitations

The disposable project remains open and unsaved for owner review. Saved-file
hashes cannot prove unsaved in-memory state is unchanged. The heartbeat became
stale after the sequence and requires the documented manual AE recovery path
before another live operation. No automatic restart, save, repair, or replay
was performed.
