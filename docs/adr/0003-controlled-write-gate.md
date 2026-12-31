# ADR 0003: Gate controlled write operations

Status: accepted for Phase 5.

Mutation tools are typed and allowlisted, but remain disabled unless the Rust process is explicitly configured with `AE_MCP_WRITE_ENABLED=1` and `AE_MCP_WRITE_PROJECT_PATH` points to an owner-authorized disposable project. Each request repeats the project path and carries the explicit authorization marker. The known test project is protected by default. Layer edits additionally require fresh expected name, index, source type, and source name metadata; delete requires explicit confirmation.

Rust validates parameters and identity before writing a mailbox request. ExtendScript repeats authorization, project identity, identifier, and operation validation at the host boundary. Mutation responses retain UUID, operation, outcome, runtime generation, affected IDs, metadata, and error code. A timeout after execution begins remains `outcome_unknown` and is never automatically replayed.

Mutation execution markers are durable within the project-owned mailbox. Existing malformed, oversized, unreadable, incomplete, or identity-mismatched markers fail closed as `outcome_unknown`; they never trigger a second write. Response publication retries reuse the marker response. Undo groups improve user-history cleanup but do not provide transactional rollback. Phase 6 permits only composition settings, layer timing, position/scale/rotation/opacity, and bounded numeric keyframes with linear or hold interpolation. No expressions, arbitrary property paths, arbitrary JSX, shell execution, remote endpoint, autonomous editing, or automatic deletion is exposed.
