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
    GetCompositionInfo,
    ListLayers,
    GetLayerInfo,
    GetLayerTransform,
    ListProjectItems,
    GetSelection,
    CreateComposition,
    CreateTextLayer,
    CreateSolidLayer,
    CreateNullLayer,
    RenameLayer,
    DeleteLayer,
    UpdateCompositionSettings,
    SetLayerTiming,
    SetLayerTransform,
    SetKeyframes,
    GetPropertyKeyframes,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestEnvelope {
    pub protocol_version: u32,
    pub request_id: Uuid,
    pub runtime_generation: Option<String>,
    pub operation: Operation,
    pub payload: serde_json::Value,
    pub deadline_unix_ms: u64,
    #[serde(default)]
    pub submitted_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Completed,
    Rejected,
    CancelledBeforeExecution,
    #[serde(rename = "partially_completed")]
    PartiallyCompleted,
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
    #[serde(default)]
    pub host_received_unix_ms: Option<u64>,
    #[serde(default)]
    pub host_completed_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PageInput {
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompositionInput {
    pub composition_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LayerInput {
    pub composition_id: u64,
    pub layer_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WriteAuthorization {
    pub project_path: String,
    pub authorization: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateCompositionInput {
    #[serde(flatten)]
    pub guard: WriteAuthorization,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub frame_rate: f64,
    pub duration_seconds: f64,
    pub background_color: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateTextLayerInput {
    #[serde(flatten)]
    pub guard: WriteAuthorization,
    pub composition_id: u64,
    pub text: String,
    pub name: String,
    pub position: Option<Vec<f64>>,
    pub font_size: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateSolidLayerInput {
    #[serde(flatten)]
    pub guard: WriteAuthorization,
    pub composition_id: u64,
    pub name: String,
    pub color: Vec<f64>,
    pub width: u32,
    pub height: u32,
    pub duration_seconds: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateNullLayerInput {
    #[serde(flatten)]
    pub guard: WriteAuthorization,
    pub composition_id: u64,
    pub name: String,
    pub duration_seconds: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RenameLayerInput {
    #[serde(flatten)]
    pub guard: WriteAuthorization,
    pub composition_id: u64,
    pub layer_id: u64,
    pub expected_name: String,
    pub expected_index: u32,
    pub expected_source_type: String,
    pub expected_source_name: Option<String>,
    pub new_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteLayerInput {
    #[serde(flatten)]
    pub guard: WriteAuthorization,
    pub composition_id: u64,
    pub layer_id: u64,
    pub confirmation: String,
    pub expected_name: String,
    pub expected_index: u32,
    pub expected_source_type: String,
    pub expected_source_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdateCompositionSettingsInput {
    #[serde(flatten)]
    pub guard: WriteAuthorization,
    pub composition_id: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_seconds: Option<f64>,
    pub frame_rate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LayerTargetInput {
    #[serde(flatten)]
    pub guard: WriteAuthorization,
    pub composition_id: u64,
    pub layer_id: u64,
    pub expected_name: String,
    pub expected_index: u32,
    pub expected_source_type: String,
    pub expected_source_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetLayerTimingInput {
    #[serde(flatten)]
    pub target: LayerTargetInput,
    pub in_point_seconds: Option<f64>,
    pub out_point_seconds: Option<f64>,
    pub start_time_seconds: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetLayerTransformInput {
    #[serde(flatten)]
    pub target: LayerTargetInput,
    pub is_3d: bool,
    pub position: Option<Vec<f64>>,
    pub scale: Option<Vec<f64>>,
    pub rotation: Option<f64>,
    pub opacity: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct KeyframeInput {
    pub time_seconds: f64,
    pub value: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetKeyframesInput {
    #[serde(flatten)]
    pub target: LayerTargetInput,
    pub property: String,
    pub is_3d: bool,
    pub keyframes: Vec<KeyframeInput>,
    pub interpolation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetPropertyKeyframesInput {
    pub composition_id: u64,
    pub layer_id: u64,
    pub property: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PropertyKeyframe {
    pub time_seconds: f64,
    pub value: serde_json::Value,
    pub in_interpolation: String,
    pub out_interpolation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PropertyKeyframes {
    pub found: bool,
    pub error_code: Option<String>,
    pub detail: String,
    pub composition_id: Option<u64>,
    pub layer_id: Option<u64>,
    pub property: String,
    pub keyframes: Vec<PropertyKeyframe>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MutationResult {
    pub request_id: String,
    pub operation: String,
    pub outcome: String,
    pub runtime_generation: Option<String>,
    pub affected_composition_id: Option<u64>,
    pub affected_layer_id: Option<u64>,
    pub metadata: serde_json::Value,
    pub error_code: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompositionPageInput {
    pub composition_id: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompositionDetail {
    pub found: bool,
    pub error_code: Option<String>,
    pub detail: String,
    pub id: Option<u64>,
    pub name: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
    pub duration_seconds: Option<f64>,
    pub layer_count: Option<u32>,
    pub current_time_seconds: Option<f64>,
    pub work_area_start_seconds: Option<f64>,
    pub work_area_duration_seconds: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LayerSummary {
    pub id: u64,
    pub index: u32,
    pub name: String,
    pub source_type: String,
    pub source_name: Option<String>,
    pub in_point_seconds: f64,
    pub out_point_seconds: f64,
    pub enabled: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LayerPage {
    pub composition_id: u64,
    pub page: u32,
    pub page_size: u32,
    pub total: u32,
    pub layers: Vec<LayerSummary>,
    pub detail: String,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LayerDetail {
    pub found: bool,
    pub error_code: Option<String>,
    pub detail: String,
    pub layer: Option<LayerSummary>,
    pub source_metadata: serde_json::Value,
    pub flags: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TransformValue {
    pub supported: bool,
    pub value: Option<serde_json::Value>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LayerTransform {
    pub found: bool,
    pub error_code: Option<String>,
    pub detail: String,
    pub layer_id: Option<u64>,
    pub position: TransformValue,
    pub scale: TransformValue,
    pub rotation: TransformValue,
    pub opacity: TransformValue,
    pub anchor_point: TransformValue,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProjectItemSummary {
    pub id: u64,
    pub name: String,
    pub item_type: String,
    pub parent_folder_id: Option<u64>,
    pub index: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProjectItemPage {
    pub page: u32,
    pub page_size: u32,
    pub total: u32,
    pub items: Vec<ProjectItemSummary>,
    pub detail: String,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SelectionInfo {
    pub active_composition_id: Option<u64>,
    pub selected_layers: Vec<LayerSummary>,
    pub selected_project_items: Vec<ProjectItemSummary>,
    pub detail: String,
    #[serde(default)]
    pub error_code: Option<String>,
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
    #[serde(default)]
    pub runtime_status: Option<String>,
    #[serde(default)]
    pub callback_count: Option<u64>,
    #[serde(default)]
    pub last_callback_at: Option<u64>,
    #[serde(default)]
    pub last_successful_publication_at: Option<u64>,
    #[serde(default)]
    pub failure_reason: Option<String>,
    #[serde(default)]
    pub scheduler_interval_ms: Option<u64>,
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
    pub timestamp: u64,
    pub app_version: String,
    pub project: Option<ProjectInfo>,
    pub compositions: Vec<CompositionInfo>,
    #[serde(default)]
    pub runtime_status: Option<String>,
    #[serde(default)]
    pub callback_count: Option<u64>,
    #[serde(default)]
    pub last_callback_at: Option<u64>,
    #[serde(default)]
    pub last_heartbeat_at: Option<u64>,
    #[serde(default)]
    pub scheduler_interval_ms: Option<u64>,
    #[serde(default)]
    pub heartbeat_interval_ms: Option<u64>,
    #[serde(default)]
    pub last_successful_publication_at: Option<u64>,
    #[serde(default)]
    pub failure_reason: Option<String>,
    #[serde(default)]
    pub scheduler_task_id: Option<i32>,
    #[serde(default)]
    pub scheduler_registration_count: Option<u64>,
}
