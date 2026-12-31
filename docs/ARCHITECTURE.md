# Architecture

`MCP client -> rmcp stdio -> tool router/schema validation -> bounded single-flight scheduler -> versioned request mailbox -> ExtendScript startup runtime -> atomic response mailbox -> After Effects`.

The Rust process is persistent and the bridge boundary is single-instance by design. Requests contain protocol version 2, UUID request IDs, an allowlisted typed operation, a runtime generation, a deadline, and a bounded payload. Results are correlated by UUID and generation, published atomically, retained in a bounded in-memory cache, and never automatically replayed after uncertainty. One host request may execute at a time. Heartbeats are bounded to 256 KiB, use numeric Unix epoch milliseconds because AE 16.1.1 lacks `Date.prototype.toISOString`, require freshness of two seconds, and cap compositions at 100. Process detection is diagnostic only.

The explicit connection states are `disconnected`, `connecting`, `ready`, `busy`, and `stale`; request failures use `outcome_unknown` when execution may have begun. A stale host can leave mailbox files behind. Recovery is manual: inspect `scripts\doctor.ps1`, do not replay uncertain requests, restart After Effects, and remove only the project-owned bridge with `scripts\uninstall-bridge.ps1` if required.

Phase 3 adds typed read-only operations for composition metadata, paginated layers, layer metadata/transforms, paginated project items, and selection. Host-side property access is performed once per request and returns explicit unsupported-property values. Duplicate names are not identifiers. A loopback broker remains out of scope and would have to retain per-instance serialization, deadlines, stale-result rejection, and explicit outcome-unknown handling.

