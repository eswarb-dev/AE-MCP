# Architecture

`MCP client -> rmcp stdio -> tool router/schema validation -> read-only bridge adapter -> atomic heartbeat mailbox -> ExtendScript startup runtime -> After Effects`.

The Rust process is persistent and the bridge boundary is single-instance by design. The current Phase 1 read surface reads one bounded JSON heartbeat, rejects files above 1 MiB, requires a heartbeat no older than two seconds, and caps compositions at 100. Process detection is diagnostic only. A fresh generation ID and timestamp distinguish a live runtime from a stale file.

Phase 2 can add a loopback broker without changing the MCP-facing tool boundary. It must retain per-instance serialization, deadlines, stale-result rejection, and explicit outcome-unknown handling for interrupted in-flight operations.

