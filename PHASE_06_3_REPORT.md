# AE-MCP Phase 6.3 Report — Live Runtime Lifecycle Certification

## Certification result

**PASS.** The owner refreshed the bridge and the live runtime remained healthy
through two 120-second read-only windows, a normal MCP client exit, and a new
MCP client start. No mutations, JSX dispatches, saves, renders, closes, or
repairs occurred.

## Preflight

- Repository: `E:\Projects\Eswar\ae-mcp`
- Branch: `main`
- Repository/installed JSX SHA-256:
  `189DACD325D6856314C51583C64E0EE5F3F6A8A09EC168258EFF2D14DFBF1432`
- AE process: running; version `16.1.1x4`
- Authorized project path: `D:\AE Projects\ae-mcp-write-test.aep`
- Write authorization: disabled for all MCP clients
- Runtime generation: `jsx-1798735891701`
- Initial lifecycle: `running`, task ID `1`, registration count `1`, failure
  reason `null`

## Heartbeat measurements

### Before MCP exit

Observed for 120 seconds. Callback count advanced from `366` to `774`.
Generation remained `jsx-1798735891701`; task ID and registration count stayed
`1/1`; last successful publication timestamps advanced continuously; failure
reason remained null. Heartbeat age stayed approximately 0–1.1 seconds.

### After normal MCP exit

The first client initialized, discovered all 22 tools, completed read-only
project/composition/project-item/selection probes, closed stdin, and exited
normally with exit code `0`.

Observed for another 120 seconds. Callback count advanced from `870` to
`1279`. Generation remained unchanged; task ID and registration count stayed
`1/1`; publication timestamps continued advancing; failure reason remained
null. Heartbeat age stayed approximately 0–1.2 seconds.

### New MCP client

The second client initialized successfully, discovered 22 tools, repeated the
read-only probes, and exited normally with code `0`. Its connection status
reported `ready`, fresh heartbeat, callback count `1331`, and the same runtime
generation.

## Read-only probe results

Both clients successfully called:

- `ae_connection_status`: ready, fresh, lifecycle running
- `ae_get_project_info`: exact disposable path, project open
- `ae_list_compositions`: valid empty list
- `ae_list_project_items`: valid empty list
- `ae_get_selection`: valid empty selection with `error_code` null

MCP initialization and tool discovery passed with 22 tools. Process presence
was reported separately from heartbeat freshness; both were healthy during the
certification windows.

## Project integrity

- Protected AEP before/after:
  `D8380B0BDA514724EA564E0586475C437843437734DF236E68B0BCD16C23DDB5`
- Disposable AEP before/after:
  `B2AC9F21D29A92A6747883A81937CA0F23BA69DD85B1239E9E0F64DC017C7981`

No project mutation was dispatched, and no write authorization was enabled.

## Validation

- `cargo fmt --all -- --check`: passed
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
- `cargo test --workspace`: passed, 29 tests
- `cargo build --release`: passed

## Limitations

This certifies lifecycle continuity for the refreshed runtime under read-only
MCP client exit/restart. It does not certify behavior during AE modal dialogs,
host-thread blocking, renders, or runtime crashes. No automatic recovery or
host restart was exercised.
