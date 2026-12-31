# Roadmap

Phase 1: repository foundation, stdio MCP, read-only heartbeat bridge, host discovery, installer/doctor, and validation scaffolding.

Phase 2: versioned typed file IPC, UUID correlation, deadlines/cancellation markers, stale-generation rejection, bounded retention, single-flight scheduling, and failure-mode tests.

Phase 3: read-only composition/layer/transform/project-item/selection inspection with bounded pagination and stable IDs. Live certification against `D:\AE Projects\mcp-test.aep` is gated by a loaded startup runtime and is reported separately from mock/unit results.

Phase 4: measured low-latency mailbox scheduling and live inspection certification. The mailbox remains local file IPC; the 250 ms request scheduler, bounded configurable deadline, timing fields, lifecycle state, and AE 16.1.1 compatibility are certified.

Phase 5: controlled composition/layer creation and rename/delete tools with disabled-by-default write authorization, project identity protection, typed validation, and no arbitrary JSX. Live writes require an owner-authorized disposable project and are separate from read-only certification.

Later phases may address composition editing, animation, rendering, and remote connectivity. They are deliberately out of scope here.

