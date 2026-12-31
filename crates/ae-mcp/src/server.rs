use crate::{bridge::FileBridge, protocol::*};
use rmcp::{
    Json, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Empty {}

#[derive(Clone)]
pub struct AeServer {
    bridge: Arc<FileBridge>,
    tool_router: ToolRouter<Self>,
}
impl AeServer {
    pub fn new(bridge: Arc<FileBridge>) -> Self {
        Self {
            bridge,
            tool_router: Self::tool_router(),
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for AeServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions("AE-MCP exposes read-only inspection plus explicitly authorized, protected write tools. Write mode is disabled by default and never executes arbitrary scripts.")
    }
}

#[tool_router(router = tool_router)]
impl AeServer {
    #[tool(
        name = "ae_ping",
        description = "Verify that the AE-MCP server is operational.",
        annotations(title = "AE ping", read_only_hint = true)
    )]
    pub async fn ping(&self, Parameters(_): Parameters<Empty>) -> Json<PingResponse> {
        Json(PingResponse {
            ok: true,
            server: "ae-mcp".into(),
            protocol_version: "2026-06-18".into(),
        })
    }
    #[tool(
        name = "ae_connection_status",
        description = "Return server, After Effects, bridge, and heartbeat state.",
        annotations(title = "AE connection status", read_only_hint = true)
    )]
    pub async fn connection_status(
        &self,
        Parameters(_): Parameters<Empty>,
    ) -> Json<ConnectionStatus> {
        Json(self.bridge.status().await)
    }
    #[tool(
        name = "ae_get_application_info",
        description = "Retrieve installed After Effects and live host metadata.",
        annotations(title = "AE application info", read_only_hint = true)
    )]
    pub async fn application_info(
        &self,
        Parameters(_): Parameters<Empty>,
    ) -> Json<ApplicationInfo> {
        Json(self.bridge.app_info().await)
    }
    #[tool(
        name = "ae_get_project_info",
        description = "Retrieve safe read-only metadata for the currently open project.",
        annotations(title = "AE project info", read_only_hint = true)
    )]
    pub async fn project_info(&self, Parameters(_): Parameters<Empty>) -> Json<ProjectInfo> {
        Json(self.bridge.project_info().await)
    }
    #[tool(
        name = "ae_list_compositions",
        description = "Return a bounded read-only list of current compositions.",
        annotations(title = "AE list compositions", read_only_hint = true)
    )]
    pub async fn list_compositions(
        &self,
        Parameters(_): Parameters<Empty>,
    ) -> Json<CompositionList> {
        Json(self.bridge.compositions().await)
    }
    #[tool(
        name = "ae_get_composition_info",
        description = "Return read-only metadata for a composition by stable ID.",
        annotations(title = "AE composition info", read_only_hint = true)
    )]
    pub async fn composition_info(
        &self,
        Parameters(input): Parameters<CompositionInput>,
    ) -> Json<CompositionDetail> {
        Json(self.bridge.composition_info(input).await)
    }
    #[tool(
        name = "ae_list_layers",
        description = "Return a bounded page of read-only layer summaries for a composition.",
        annotations(title = "AE list layers", read_only_hint = true)
    )]
    pub async fn list_layers(
        &self,
        Parameters(input): Parameters<CompositionPageInput>,
    ) -> Json<LayerPage> {
        Json(self.bridge.list_layers(input).await)
    }
    #[tool(
        name = "ae_get_layer_info",
        description = "Return read-only metadata for a layer by stable composition and layer IDs.",
        annotations(title = "AE layer info", read_only_hint = true)
    )]
    pub async fn layer_info(&self, Parameters(input): Parameters<LayerInput>) -> Json<LayerDetail> {
        Json(self.bridge.layer_info(input).await)
    }
    #[tool(
        name = "ae_get_layer_transform",
        description = "Return read-only transform values for a layer.",
        annotations(title = "AE layer transform", read_only_hint = true)
    )]
    pub async fn layer_transform(
        &self,
        Parameters(input): Parameters<LayerInput>,
    ) -> Json<LayerTransform> {
        Json(self.bridge.layer_transform(input).await)
    }
    #[tool(
        name = "ae_list_project_items",
        description = "Return a bounded page of read-only project item summaries.",
        annotations(title = "AE list project items", read_only_hint = true)
    )]
    pub async fn list_project_items(
        &self,
        Parameters(input): Parameters<PageInput>,
    ) -> Json<ProjectItemPage> {
        Json(self.bridge.list_project_items(input).await)
    }
    #[tool(
        name = "ae_get_selection",
        description = "Return the current read-only composition, layer, and project-item selection.",
        annotations(title = "AE selection", read_only_hint = true)
    )]
    pub async fn selection(&self, Parameters(_): Parameters<Empty>) -> Json<SelectionInfo> {
        Json(self.bridge.selection().await)
    }
    #[tool(
        name = "ae_create_composition",
        description = "Create a composition only in an explicitly authorized disposable project.",
        annotations(title = "AE create composition", read_only_hint = false)
    )]
    pub async fn create_composition(
        &self,
        Parameters(input): Parameters<CreateCompositionInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.create_composition(input).await)
    }
    #[tool(
        name = "ae_create_text_layer",
        description = "Create a text layer only in an explicitly authorized disposable project.",
        annotations(title = "AE create text layer", read_only_hint = false)
    )]
    pub async fn create_text_layer(
        &self,
        Parameters(input): Parameters<CreateTextLayerInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.create_text_layer(input).await)
    }
    #[tool(
        name = "ae_create_solid_layer",
        description = "Create a solid layer only in an explicitly authorized disposable project.",
        annotations(title = "AE create solid layer", read_only_hint = false)
    )]
    pub async fn create_solid_layer(
        &self,
        Parameters(input): Parameters<CreateSolidLayerInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.create_solid_layer(input).await)
    }
    #[tool(
        name = "ae_create_null_layer",
        description = "Create a null layer only in an explicitly authorized disposable project.",
        annotations(title = "AE create null layer", read_only_hint = false)
    )]
    pub async fn create_null_layer(
        &self,
        Parameters(input): Parameters<CreateNullLayerInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.create_null_layer(input).await)
    }
    #[tool(
        name = "ae_rename_layer",
        description = "Rename a layer only in an explicitly authorized disposable project.",
        annotations(title = "AE rename layer", read_only_hint = false)
    )]
    pub async fn rename_layer(
        &self,
        Parameters(input): Parameters<RenameLayerInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.rename_layer(input).await)
    }
    #[tool(
        name = "ae_delete_layer",
        description = "Delete a specifically confirmed layer only in an authorized disposable project.",
        annotations(title = "AE delete layer", read_only_hint = false)
    )]
    pub async fn delete_layer(
        &self,
        Parameters(input): Parameters<DeleteLayerInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.delete_layer(input).await)
    }
    #[tool(
        name = "ae_update_composition_settings",
        description = "Update validated settings of an authorized disposable composition.",
        annotations(title = "AE update composition settings", read_only_hint = false)
    )]
    pub async fn update_composition_settings(
        &self,
        Parameters(input): Parameters<UpdateCompositionSettingsInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.update_composition_settings(input).await)
    }
    #[tool(
        name = "ae_set_layer_timing",
        description = "Set bounded in-point, out-point, or start time for an authorized layer.",
        annotations(title = "AE set layer timing", read_only_hint = false)
    )]
    pub async fn set_layer_timing(
        &self,
        Parameters(input): Parameters<SetLayerTimingInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.set_layer_timing(input).await)
    }
    #[tool(
        name = "ae_set_layer_transform",
        description = "Set allowlisted 2D or 3D transform values for an authorized layer.",
        annotations(title = "AE set layer transform", read_only_hint = false)
    )]
    pub async fn set_layer_transform(
        &self,
        Parameters(input): Parameters<SetLayerTransformInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.set_layer_transform(input).await)
    }
    #[tool(
        name = "ae_set_keyframes",
        description = "Set bounded typed numeric transform keyframes without expressions.",
        annotations(title = "AE set keyframes", read_only_hint = false)
    )]
    pub async fn set_keyframes(
        &self,
        Parameters(input): Parameters<SetKeyframesInput>,
    ) -> Json<MutationResult> {
        Json(self.bridge.set_keyframes(input).await)
    }
    #[tool(
        name = "ae_get_property_keyframes",
        description = "Read bounded keyframe metadata for an allowlisted transform property.",
        annotations(title = "AE get property keyframes", read_only_hint = true)
    )]
    pub async fn property_keyframes(
        &self,
        Parameters(input): Parameters<GetPropertyKeyframesInput>,
    ) -> Json<PropertyKeyframes> {
        Json(self.bridge.property_keyframes(input).await)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_schema_is_object() {
        let _ = schemars::schema_for!(Empty);
    }
}
