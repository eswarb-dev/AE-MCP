# Roadmap

Phase 1: repository foundation, stdio MCP, read-only heartbeat bridge, host discovery, installer/doctor, and validation scaffolding.

Phase 2 (current): versioned typed file IPC, UUID correlation, deadlines/cancellation markers, stale-generation rejection, bounded retention, single-flight scheduling, and failure-mode tests. Live AE validation remains gated by an owner-controlled AE restart with a test project.

Phase 2: only after review, consider a localhost broker/Streamable HTTP adapter, richer correlation and cancellation, measured bridge benchmarks, and a real-host test harness.

Later phases may address composition editing, animation, rendering, and remote connectivity. They are deliberately out of scope here.

