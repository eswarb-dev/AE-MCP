# ADR 0002: Use a heartbeat file mailbox for Phase 1

Status: accepted for Phase 2. A resident startup JSX heartbeat plus a typed file mailbox is less disruptive than spawning `AfterFX.exe -r` per call and avoids network calls inside AE. UUID correlation, atomic publication, freshness and generation IDs, bounded envelopes, cancellation markers, stale response rejection, and single-flight scheduling provide reliable local IPC. A loopback broker is not justified yet: stdio plus one local bridge is sufficient and keeps the attack surface smaller. Future Streamable HTTP/Secure MCP Tunnel integration should terminate at the Rust layer and remain authenticated/local-policy controlled; no endpoint is exposed here.

