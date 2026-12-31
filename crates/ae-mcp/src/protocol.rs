use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_COMPOSITIONS: usize = 100;
pub const PROTOCOL_VERSION: u32 = 2;
pub const MAX_ENVELOPE_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    GetApplicationInfo,
    GetProjectInfo,
    ListCompositions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestEnvelope {
    pub protocol_version: u32,
    pub request_id: Uuid,
    pub runtime_generation: Option<String>,
    pub operation: Operation,
    pub payload: serde_json::Value,
    pub deadline_unix_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Completed,
    Rejected,
    CancelledBeforeExecution,
    #[serde(rename = "outcome_unknown")]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseEnvelope {
    pub protocol_version: u32,
    pub request_id: Uuid,
    pub runtime_generation: String,
    pub operation: Operation,
    pub outcome: Outcome,
    pub data: Option<serde_json::Value>,
    pub error_code: Option<String>,
    pub detail: String,
}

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
