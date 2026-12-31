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
            .with_instructions("AE-MCP Phase 1 exposes read-only After Effects inspection tools. Host state is never inferred from process presence alone.")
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_schema_is_object() {
        let _ = schemars::schema_for!(Empty);
    }
}
