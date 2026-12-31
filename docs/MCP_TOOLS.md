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

Every write input also requires `project_path` and `authorization=AE_MCP_WRITE_AUTHORIZED`. The Rust server additionally requires `AE_MCP_WRITE_ENABLED=1` and `AE_MCP_WRITE_PROJECT_PATH` to identify an owner-authorized disposable project. The protected `D:\AE Projects\mcp-test.aep` is rejected by default. Write responses include request ID, operation, outcome, runtime generation, affected IDs, metadata, and error code.

Live write testing is not performed against the certified read-only project. An owner must create or open a disposable project and explicitly configure the write environment before any mutation test.
