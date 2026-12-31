# ADR 0002: Use a heartbeat file mailbox for Phase 1

Status: accepted for Phase 1. A resident startup JSX heartbeat is less disruptive than spawning `AfterFX.exe -r` per call and avoids making network calls inside AE. Atomic publication, freshness, generation IDs, bounded reads, and read-only metadata provide a small verifiable bridge. Command/result scheduling and loopback IPC remain Phase 2 work.

