use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const MAX_COMPOSITIONS: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PingResponse {
    pub ok: bool,
    pub server: String,
    pub protocol_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ConnectionStatus {
    pub server_running: bool,
    pub after_effects_process_detected: bool,
    pub bridge_connected: bool,
    pub bridge_responsive: bool,
    pub status: String,
    pub heartbeat_age_ms: Option<u64>,
    pub runtime_generation: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApplicationInfo {
    pub version: Option<String>,
    pub executable: Option<String>,
    pub process_detected: bool,
    pub bridge_responsive: bool,
    pub host_metadata: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProjectInfo {
    pub open: bool,
    pub name: Option<String>,
    pub path: Option<String>,
    pub dirty: Option<bool>,
    pub item_count: Option<u32>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompositionInfo {
    pub name: String,
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub duration_seconds: f64,
    pub frame_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompositionList {
    pub project_open: bool,
    pub compositions: Vec<CompositionInfo>,
    pub truncated: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Heartbeat {
    pub runtime_generation: String,
    pub timestamp: String,
    pub app_version: String,
    pub project: Option<ProjectInfo>,
    pub compositions: Vec<CompositionInfo>,
}
