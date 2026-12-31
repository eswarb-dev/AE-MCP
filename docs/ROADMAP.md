# Roadmap

Phase 1: repository foundation, stdio MCP, read-only heartbeat bridge, host discovery, installer/doctor, and validation scaffolding.

Phase 2: versioned typed file IPC, UUID correlation, deadlines/cancellation markers, stale-generation rejection, bounded retention, single-flight scheduling, and failure-mode tests.

Phase 3 (current): read-only composition/layer/transform/project-item/selection inspection with bounded pagination and stable IDs. Live certification against `D:\AE Projects\mcp-test.aep` is gated by a loaded startup runtime and is reported separately from mock/unit results.

Phase 4: only after live certification, consider a localhost broker/Streamable HTTP adapter, richer correlation and cancellation, measured bridge benchmarks, and broader host compatibility.

Later phases may address composition editing, animation, rendering, and remote connectivity. They are deliberately out of scope here.

