# AE-MCP Phase 6.2 Report — Bridge Runtime Lifecycle Reliability

## Outcome

Lifecycle diagnostics and fail-safe runtime ownership were hardened offline.
The observed live runtime remains stale and was not restarted or revived. No
JSX was dispatched and neither AEP was modified.

## Observed root-cause evidence

The Phase 6.1 log ends with repeated successful callback, heartbeat
serialization, file open/write/close/rename, and heartbeat publication entries.
The final recorded callback was successful at callback count `1497`; there is
no logged callback exception, publication failure, or scheduler cancellation
before progress stopped. The heartbeat retained lifecycle `running` and
generation `jsx-1798731724353`.

After the Phase 6.1 MCP process exited, the heartbeat later stopped advancing.
That temporal correlation is evidence that the host/runtime became unavailable
after testing, but it does not prove that MCP process exit caused the AE
scheduler to stop. A 120-second read-only observation showed callback count
remaining `1497` and timestamp unchanged at every sample. At the time of the
diagnostic probe, `AfterFX.exe` was not detected. Root-cause confidence is:

- high that the mailbox heartbeat stopped advancing;
- high that the final recorded callback and publication succeeded;
- low-to-moderate that MCP process exit caused the stop;
- unresolved whether AE exited, was closed, or its scheduler stalled after the
  final successful callback.

## Lifecycle hardening

The JSX runtime now:

- cancels any owned prior task, including an inactive runtime's residual task,
  before registering a replacement;
- records last successful heartbeat publication, bounded failure reason,
  scheduler task ID, and scheduler registration count;
- records callback, heartbeat, scheduling, and manual-stop failure reasons;
- preserves single-flight request processing and never auto-revives uncertain
  work or replays mutations.

Rust connection diagnostics now expose lifecycle state, callback count, last
callback time, last successful publication, scheduler interval, and failure
reason. Stale heartbeats are distinguished from reported stopped runtimes,
observable scheduling failures, and absent/unavailable bridges.

## Live diagnostics

- MCP initialization: passed
- MCP discovery: passed, 22 tools
- Connection status: `stale`
- Observed lifecycle: `running` in the last heartbeat
- Runtime generation: `jsx-1798731724353`
- Callback count: `1497`, unchanged for the 120-second observation
- Current AfterFX process detection: false
- No live recovery claim is made

The installed bridge remains the previous source because this phase did not
perform an owner-controlled refresh:

- Repository JSX SHA-256:
  `189DACD325D6856314C51583C64E0EE5F3F6A8A09EC168258EFF2D14DFBF1432`
- Installed JSX SHA-256:
  `454EC23D3581B5585BD5ED979CE519A269A0E26425EFFB4EDBCFF079F63AEF53`

Manual refresh, when the owner is ready:

```powershell
./scripts/uninstall-bridge.ps1 -DryRun
./scripts/uninstall-bridge.ps1
./scripts/install-bridge.ps1 -DryRun
./scripts/install-bridge.ps1
```

Restart After Effects through the owner's normal UI workflow, verify the
installed hash equals the repository hash, and wait for a new advancing
heartbeat before any MCP request. Do not replay uncertain requests.

## Regression and validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 29 tests
- `cargo build --release`: passed
- Regression coverage includes duplicate initialization/task cancellation,
  callback exception markers, publication failure diagnostics, stale status
  evidence, generation changes, timeout uncertainty, duplicate delivery, and
  mutation non-replay behavior.

## Project safety

- Protected AEP SHA-256 unchanged:
  `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`
- Disposable AEP SHA-256 unchanged:
  `B2AC9F21D29A92A6747883A81937CA0F23BA69DD85B1239E9E0F64DC017C7981`
- No save, close, render, repair, restart, mutation, or JSX dispatch occurred.

## Limitations

The same AE runtime was not restarted because this phase forbids automatic
restart. MCP process exit/restart independence cannot be conclusively tested
while the host is stale. The new lifecycle fields require a manual bridge
refresh and new AE runtime before live certification.
