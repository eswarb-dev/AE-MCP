# Technology evaluation

Rust was selected for the production runtime because it provides a small persistent Windows binary, strong typing for protocol boundaries, Tokio async primitives, and the official Rust MCP SDK (`rmcp`). TypeScript remains useful for quick file-IPC prototypes, but its Node runtime adds a larger deployment surface for this local native integration. Blood was not introduced: its Windows x86-64 compiler support is experimental, and no reproducible local compiler/IPC benchmark was available without adding an unrelated toolchain.

Reference findings:

- [adobe-mcp-rs](https://github.com/Aodaruma/adobe-mcp-rs): persistent daemon/broker, per-instance scheduling, request IDs, and startup JSX.
- [kumo mcp-aftereffects](https://github.com/kumoproductions/mcp-aftereffects): file IPC and per-call `AfterFX.exe -r`; the latter can foreground AE and drop calls when the host does not pick them up.
- [TheLlamainator after-effects-mcp](https://github.com/MotionDevLab/after-effects-mcp-TheLlamainator): ScriptUI/file polling and the required scripting permission.
- [anomalyco/blood](https://github.com/anomalyco/blood): native language project; Windows x86-64 is experimental in the reviewed release notes.

This repository is an original minimal implementation and does not copy reference source. No benchmark numbers are invented: the release benchmark script explicitly reports that host-side measurement remains pending a running AE instance.

