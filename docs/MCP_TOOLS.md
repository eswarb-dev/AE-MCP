# MCP tools

## Read-only tools

The eleven certified inspection tools remain available: `ae_ping`, `ae_connection_status`, `ae_get_application_info`, `ae_get_project_info`, `ae_list_compositions`, `ae_get_composition_info`, `ae_list_layers`, `ae_get_layer_info`, `ae_get_layer_transform`, `ae_list_project_items`, and `ae_get_selection`.

## Controlled write tools

Phase 5 adds:

- `ae_create_composition`: name, dimensions, frame rate, duration, background color.
- `ae_create_text_layer`: composition ID, text, name, optional position and font size.
- `ae_create_solid_layer`: composition ID, name, color, dimensions, duration.
- `ae_create_null_layer`: composition ID, name, optional duration.
- `ae_rename_layer`: composition/layer IDs, fresh expected current layer name, index, source type, source name, and new name.
- `ae_delete_layer`: composition/layer IDs, `confirmation=DELETE_LAYER`, and fresh expected current layer name, index, source type, and source name.
- `ae_update_composition_settings`: an authorized composition ID and one or more validated dimensions, duration, or frame-rate values.
- `ae_set_layer_timing`: a fresh layer target plus bounded in-point, out-point, and/or start-time values.
- `ae_set_layer_transform`: a fresh layer target, explicit 2D/3D mode, and allowlisted position, scale, rotation, or opacity values.
- `ae_set_keyframes`: a fresh layer target, one allowlisted transform property, strictly ordered numeric/vector keyframes, and `linear` or `hold` interpolation.
- `ae_get_property_keyframes`: read-only bounded metadata for `position`, `scale`, `rotation`, or `opacity` keyframes.

Every write input also requires `project_path` and `authorization=AE_MCP_WRITE_AUTHORIZED`. The Rust server additionally requires `AE_MCP_WRITE_ENABLED=1` and `AE_MCP_WRITE_PROJECT_PATH` to identify an owner-authorized disposable project. The protected `D:\AE Projects\mcp-test.aep` is rejected by default. Write responses include request ID, operation, outcome, runtime generation, affected IDs, metadata, and error code.

Live write testing is not performed against the certified read-only project. An owner must create or open a disposable project and explicitly configure the write environment before any mutation test.

Phase 6 does not expose expressions, arbitrary property paths, arbitrary JSX, rendering, or unrestricted property writes. Layer edits require fresh name/index/source metadata because AE 16.1.1 may use an index fallback when `Layer.id` is unavailable.
