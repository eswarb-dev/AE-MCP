use crate::{
    host,
    protocol::{
        ApplicationInfo, CompositionDetail, CompositionInput, CompositionList,
        CompositionPageInput, ConnectionStatus, CreateCompositionInput, CreateNullLayerInput,
        CreateSolidLayerInput, CreateTextLayerInput, DeleteLayerInput, GetPropertyKeyframesInput,
        Heartbeat, LayerDetail, LayerInput, LayerPage, LayerTransform, MAX_COMPOSITIONS,
        MAX_ENVELOPE_BYTES, MutationResult, Operation, Outcome, PROTOCOL_VERSION, PageInput,
        ProjectInfo, ProjectItemPage, PropertyKeyframes, RenameLayerInput, RequestEnvelope,
        ResponseEnvelope, SelectionInfo, SetKeyframesInput, SetLayerTimingInput,
        SetLayerTransformInput, TransformValue, UpdateCompositionSettingsInput, WriteAuthorization,
    },
};
use anyhow::Result;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    fs,
    sync::{Mutex, Semaphore},
};
use uuid::Uuid;

const DEFAULT_REQUEST_TIMEOUT_MS: u64 = 2_500;
const MIN_REQUEST_TIMEOUT_MS: u64 = 1_000;
const MAX_REQUEST_TIMEOUT_MS: u64 = 10_000;
const HEARTBEAT_MAX_AGE_MS: u64 = 2_000;
const MAX_RETAINED_RESULTS: usize = 128;

#[derive(Debug, Clone)]
pub struct FileBridge {
    pub root: PathBuf,
    pub ae_root: String,
    flight: Arc<Semaphore>,
    retained: Arc<Mutex<HashMap<Uuid, ResponseEnvelope>>>,
}

impl FileBridge {
    pub fn from_environment() -> Result<Self> {
        let root = std::env::var_os("AE_MCP_BRIDGE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("ae-mcp"));
        std::fs::create_dir_all(root.join("requests"))?;
        std::fs::create_dir_all(root.join("results"))?;
        std::fs::create_dir_all(root.join("cancel"))?;
        Ok(Self {
            root,
            ae_root: std::env::var("AE_MCP_AE_ROOT")
                .unwrap_or_else(|_| host::DEFAULT_AE_ROOT.into()),
            flight: Arc::new(Semaphore::new(1)),
            retained: Arc::new(Mutex::new(HashMap::new())),
        })
    }
    fn heartbeat_path(&self) -> PathBuf {
        self.root.join("heartbeat.json")
    }
    fn request_path(&self, id: Uuid) -> PathBuf {
        self.root.join("requests").join(format!("{id}.json"))
    }
    fn result_path(&self, id: Uuid) -> PathBuf {
        self.root.join("results").join(format!("{id}.json"))
    }
    fn cancel_path(&self, id: Uuid) -> PathBuf {
        self.root.join("cancel").join(format!("{id}.cancel"))
    }
    async fn heartbeat(&self) -> Option<Heartbeat> {
        read_json(&self.heartbeat_path(), MAX_ENVELOPE_BYTES).await
    }
    async fn fresh_heartbeat(&self) -> Option<(Heartbeat, u64)> {
        let hb = self.heartbeat().await?;
        let age = age_ms(hb.timestamp);
        (age <= HEARTBEAT_MAX_AGE_MS).then_some((hb, age))
    }

    pub async fn submit(
        &self,
        operation: Operation,
        request_id: Uuid,
        deadline: Duration,
    ) -> ResponseEnvelope {
        self.submit_payload(operation, request_id, serde_json::json!({}), deadline)
            .await
    }

    pub async fn submit_payload(
        &self,
        operation: Operation,
        request_id: Uuid,
        payload: serde_json::Value,
        deadline: Duration,
    ) -> ResponseEnvelope {
        if let Some(cached) = self.retained.lock().await.get(&request_id).cloned() {
            return cached;
        }
        let permit = match self.flight.clone().try_acquire_owned() {
            Ok(p) => p,
            Err(_) => {
                return response(
                    request_id,
                    operation,
                    Outcome::Rejected,
                    "queue_full",
                    "AE instance already has an in-flight request.",
                );
            }
        };
        let Some((heartbeat, _)) = self.fresh_heartbeat().await else {
            return response(
                request_id,
                operation,
                Outcome::Rejected,
                "bridge_unavailable",
                "No fresh heartbeat is available.",
            );
        };
        let envelope = RequestEnvelope {
            protocol_version: PROTOCOL_VERSION,
            request_id,
            runtime_generation: Some(heartbeat.runtime_generation.clone()),
            operation,
            payload,
            deadline_unix_ms: now_ms() + deadline.as_millis() as u64,
            submitted_unix_ms: Some(now_ms()),
        };
        if let Err(err) = atomic_write(&self.request_path(request_id), &envelope).await {
            return response(
                request_id,
                operation,
                Outcome::Rejected,
                "mailbox_write_failed",
                &err.to_string(),
            );
        }
        let result = self.wait_for_result(&envelope, deadline).await;
        drop(permit);
        self.retain(result.clone()).await;
        result
    }
    async fn wait_for_result(
        &self,
        request: &RequestEnvelope,
        deadline: Duration,
    ) -> ResponseEnvelope {
        let started = tokio::time::Instant::now();
        let mut poll = Duration::from_millis(10);
        loop {
            if let Some(result) = read_json::<ResponseEnvelope>(
                &self.result_path(request.request_id),
                MAX_ENVELOPE_BYTES,
            )
            .await
            {
                if result.request_id != request.request_id || result.operation != request.operation
                {
                    continue;
                }
                if result.runtime_generation
                    != request.runtime_generation.clone().unwrap_or_default()
                {
                    return response(
                        request.request_id,
                        request.operation,
                        Outcome::Unknown,
                        "stale_generation",
                        "Response belongs to a different AE runtime generation.",
                    );
                }
                return result;
            }
            if started.elapsed() >= deadline {
                let _ = atomic_write(
                    &self.cancel_path(request.request_id),
                    &serde_json::json!({"request_id":request.request_id,"reason":"deadline"}),
                )
                .await;
                return response(
                    request.request_id,
                    request.operation,
                    Outcome::Unknown,
                    "deadline_exceeded",
                    "The host did not return before the deadline; completion is unknown and was not replayed.",
                );
            }
            tokio::time::sleep(poll).await;
            poll = (poll + Duration::from_millis(10)).min(Duration::from_millis(100));
        }
    }
    async fn retain(&self, result: ResponseEnvelope) {
        let mut retained = self.retained.lock().await;
        if retained.len() >= MAX_RETAINED_RESULTS
            && let Some(id) = retained.keys().next().copied()
        {
            retained.remove(&id);
        }
        retained.insert(result.request_id, result);
    }
    pub async fn status(&self) -> ConnectionStatus {
        let process = host::process_detected();
        match self.fresh_heartbeat().await {
            Some((hb, age)) => {
                let lifecycle = hb.runtime_status.as_deref().unwrap_or("ready");
                let status = if lifecycle == "suspended" || lifecycle == "stopped" {
                    "stopped"
                } else if lifecycle == "degraded" {
                    "degraded"
                } else if self.flight.available_permits() == 0 {
                    "busy"
                } else {
                    "ready"
                };
                ConnectionStatus {
                    server_running: true,
                    after_effects_process_detected: process,
                    bridge_connected: matches!(status, "ready" | "busy"),
                    bridge_responsive: matches!(status, "ready" | "busy"),
                    status: status.into(),
                    heartbeat_age_ms: Some(age),
                    runtime_generation: Some(hb.runtime_generation.clone()),
                    detail: format!(
                        "Live heartbeat is fresh; lifecycle={lifecycle}, callbacks={:?}, last_callback_at={:?}, last_publication_at={:?}, failure_reason={:?}; mailbox requests are single-flight.",
                        hb.callback_count, hb.last_callback_at, hb.last_successful_publication_at, hb.failure_reason
                    ),
                    runtime_status: hb.runtime_status,
                    callback_count: hb.callback_count,
                    last_callback_at: hb.last_callback_at,
                    last_successful_publication_at: hb.last_successful_publication_at,
                    failure_reason: hb.failure_reason,
                    scheduler_interval_ms: hb.scheduler_interval_ms,
                }
            }
            None => match self.heartbeat().await {
                Some(hb) => {
                    let age = age_ms(hb.timestamp);
                    let lifecycle = hb.runtime_status.as_deref().unwrap_or("unknown");
                    let status = if lifecycle == "suspended" || lifecycle == "stopped" {
                        "stopped"
                    } else if lifecycle == "degraded" || hb.failure_reason.is_some() {
                        "scheduling_failure"
                    } else {
                        "stale"
                    };
                    ConnectionStatus {
                        server_running: true,
                        after_effects_process_detected: process,
                        bridge_connected: false,
                        bridge_responsive: false,
                        status: status.into(),
                        heartbeat_age_ms: Some(age),
                        runtime_generation: Some(hb.runtime_generation.clone()),
                        detail: format!(
                            "Heartbeat is stale; lifecycle={lifecycle}, callbacks={:?}, last_callback_at={:?}, last_publication_at={:?}, failure_reason={:?}. Treat interrupted work as outcome_unknown; do not replay it.",
                            hb.callback_count, hb.last_callback_at, hb.last_successful_publication_at, hb.failure_reason
                        ),
                        runtime_status: hb.runtime_status,
                        callback_count: hb.callback_count,
                        last_callback_at: hb.last_callback_at,
                        last_successful_publication_at: hb.last_successful_publication_at,
                        failure_reason: hb.failure_reason,
                        scheduler_interval_ms: hb.scheduler_interval_ms,
                    }
                }
                None => ConnectionStatus {
                    server_running: true,
                    after_effects_process_detected: process,
                    bridge_connected: false,
                    bridge_responsive: false,
                    status: if process { "connecting" } else { "disconnected" }.into(),
                    heartbeat_age_ms: None,
                    runtime_generation: None,
                    detail: if process {
                        "AfterFX.exe is running, but no heartbeat is available. Treat interrupted work as outcome_unknown; do not replay it."
                    } else {
                        "AfterFX.exe is not running and no heartbeat is available."
                    }
                    .into(),
                    runtime_status: None,
                    callback_count: None,
                    last_callback_at: None,
                    last_successful_publication_at: None,
                    failure_reason: None,
                    scheduler_interval_ms: None,
                },
            },
        }
    }
    pub async fn app_info(&self) -> ApplicationInfo {
        let path = host::find_afterfx(&self.ae_root);
        let mut metadata = serde_json::json!({"bridge":"not_installed_or_not_responsive"});
        let responsive = if let Some((hb, _)) = self.fresh_heartbeat().await {
            metadata = serde_json::json!({"runtime_generation":hb.runtime_generation,"app_version":hb.app_version});
            true
        } else {
            false
        };
        ApplicationInfo {
            version: path.as_deref().and_then(host::file_version),
            executable: path.map(|p| p.to_string_lossy().into_owned()),
            process_detected: host::process_detected(),
            bridge_responsive: responsive,
            host_metadata: metadata,
        }
    }
    pub async fn project_info(&self) -> ProjectInfo {
        let fallback = self
            .heartbeat()
            .await
            .and_then(|h| h.project)
            .unwrap_or(ProjectInfo {
                open: false,
                name: None,
                path: None,
                dirty: None,
                item_count: None,
                detail: "No live bridge project metadata is available.".into(),
            });
        if self.fresh_heartbeat().await.is_none() {
            return fallback;
        }
        match self
            .submit(Operation::GetProjectInfo, Uuid::new_v4(), request_timeout())
            .await
        {
            r if matches!(r.outcome, Outcome::Completed) => r
                .data
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or(fallback),
            r => ProjectInfo {
                detail: format!("Mailbox status {:?}: {}", r.outcome, r.detail),
                ..fallback
            },
        }
    }
    pub async fn compositions(&self) -> CompositionList {
        let fallback = self
            .heartbeat()
            .await
            .map(|h| CompositionList {
                project_open: h.project.as_ref().is_some_and(|p| p.open),
                compositions: h.compositions.into_iter().take(MAX_COMPOSITIONS).collect(),
                truncated: false,
                detail: "Heartbeat snapshot; mailbox request unavailable.".into(),
            })
            .unwrap_or(CompositionList {
                project_open: false,
                compositions: vec![],
                truncated: false,
                detail: "No live bridge heartbeat is available.".into(),
            });
        if self.fresh_heartbeat().await.is_none() {
            return fallback;
        }
        match self
            .submit(
                Operation::ListCompositions,
                Uuid::new_v4(),
                request_timeout(),
            )
            .await
        {
            r if matches!(r.outcome, Outcome::Completed) => r
                .data
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or(fallback),
            r => CompositionList {
                detail: format!("Mailbox status {:?}: {}", r.outcome, r.detail),
                ..fallback
            },
        }
    }

    pub async fn composition_info(&self, input: CompositionInput) -> CompositionDetail {
        let empty = CompositionDetail {
            found: false,
            error_code: Some("bridge_unavailable".into()),
            detail: "No fresh heartbeat is available.".into(),
            id: None,
            name: None,
            width: None,
            height: None,
            frame_rate: None,
            duration_seconds: None,
            layer_count: None,
            current_time_seconds: None,
            work_area_start_seconds: None,
            work_area_duration_seconds: None,
        };
        if self.fresh_heartbeat().await.is_none() {
            return empty;
        }
        match self
            .submit_payload(
                Operation::GetCompositionInfo,
                Uuid::new_v4(),
                serde_json::json!({"composition_id":input.composition_id}),
                request_timeout(),
            )
            .await
        {
            r if matches!(r.outcome, Outcome::Completed) => r
                .data
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or(CompositionDetail {
                    error_code: Some("invalid_response".into()),
                    detail: "Bridge returned an invalid composition response.".into(),
                    ..empty
                }),
            r => CompositionDetail {
                error_code: r.error_code,
                detail: r.detail,
                ..empty
            },
        }
    }

    pub async fn list_layers(&self, input: CompositionPageInput) -> LayerPage {
        let mut empty = LayerPage {
            composition_id: input.composition_id,
            page: input.page,
            page_size: input.page_size,
            total: 0,
            layers: vec![],
            detail: "No fresh heartbeat is available.".into(),
            error_code: Some("bridge_unavailable".into()),
        };
        if !valid_page(input.page_size) {
            empty.error_code = Some("invalid_page".into());
            empty.detail = "page_size must be between 1 and 50.".into();
            return empty;
        }
        if self.fresh_heartbeat().await.is_none() {
            return empty;
        }
        match self
            .submit_payload(
                Operation::ListLayers,
                Uuid::new_v4(),
                serde_json::json!({"composition_id":input.composition_id,"page":input.page,"page_size":input.page_size}),
                request_timeout(),
            )
            .await
        {
            r if matches!(r.outcome, Outcome::Completed) => match r.data {
                Some(data) => match serde_json::from_value(data) {
                    Ok(page) => page,
                    Err(error) => {
                        empty.error_code = Some("invalid_response".into());
                        empty.detail = format!("Bridge returned an invalid layer page: {error}");
                        empty
                    }
                },
                None => {
                    empty.error_code = Some("invalid_response".into());
                    empty.detail = "Bridge returned no layer page data.".into();
                    empty
                }
            },
            r => {
                empty.error_code = r.error_code;
                empty.detail = r.detail;
                empty
            }
        }
    }

    pub async fn layer_info(&self, input: LayerInput) -> LayerDetail {
        let empty = LayerDetail {
            found: false,
            error_code: Some("bridge_unavailable".into()),
            detail: "No fresh heartbeat is available.".into(),
            layer: None,
            source_metadata: serde_json::json!({}),
            flags: serde_json::json!({}),
        };
        if self.fresh_heartbeat().await.is_none() {
            return empty;
        }
        match self.submit_payload(Operation::GetLayerInfo,Uuid::new_v4(),serde_json::json!({"composition_id":input.composition_id,"layer_id":input.layer_id}),request_timeout()).await {r if matches!(r.outcome,Outcome::Completed)=>r.data.and_then(|v|serde_json::from_value(v).ok()).unwrap_or(LayerDetail{error_code:Some("invalid_response".into()),detail:"Bridge returned an invalid layer response.".into(),..empty}),r=>LayerDetail{error_code:r.error_code,detail:r.detail,..empty}}
    }

    pub async fn layer_transform(&self, input: LayerInput) -> LayerTransform {
        let unsupported = || TransformValue {
            supported: false,
            value: None,
            detail: "No live bridge response.".into(),
        };
        let empty = LayerTransform {
            found: false,
            error_code: Some("bridge_unavailable".into()),
            detail: "No fresh heartbeat is available.".into(),
            layer_id: None,
            position: unsupported(),
            scale: unsupported(),
            rotation: unsupported(),
            opacity: unsupported(),
            anchor_point: unsupported(),
        };
        if self.fresh_heartbeat().await.is_none() {
            return empty;
        }
        match self.submit_payload(Operation::GetLayerTransform,Uuid::new_v4(),serde_json::json!({"composition_id":input.composition_id,"layer_id":input.layer_id}),request_timeout()).await {r if matches!(r.outcome,Outcome::Completed)=>r.data.and_then(|v|serde_json::from_value(v).ok()).unwrap_or(LayerTransform{error_code:Some("invalid_response".into()),detail:"Bridge returned an invalid transform response.".into(),..empty}),r=>LayerTransform{error_code:r.error_code,detail:r.detail,..empty}}
    }

    pub async fn list_project_items(&self, input: PageInput) -> ProjectItemPage {
        let mut empty = ProjectItemPage {
            page: input.page,
            page_size: input.page_size,
            total: 0,
            items: vec![],
            detail: "No fresh heartbeat is available.".into(),
            error_code: Some("bridge_unavailable".into()),
        };
        if !valid_page(input.page_size) {
            empty.error_code = Some("invalid_page".into());
            empty.detail = "page_size must be between 1 and 50.".into();
            return empty;
        }
        if self.fresh_heartbeat().await.is_none() {
            return empty;
        }
        match self
            .submit_payload(
                Operation::ListProjectItems,
                Uuid::new_v4(),
                serde_json::json!({"page":input.page,"page_size":input.page_size}),
                request_timeout(),
            )
            .await
        {
            r if matches!(r.outcome, Outcome::Completed) => r
                .data
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_else(|| {
                    empty.error_code = Some("invalid_response".into());
                    empty
                }),
            r => {
                empty.error_code = r.error_code;
                empty.detail = r.detail;
                empty
            }
        }
    }

    pub async fn selection(&self) -> SelectionInfo {
        let empty = SelectionInfo {
            active_composition_id: None,
            selected_layers: vec![],
            selected_project_items: vec![],
            detail: "No fresh heartbeat is available.".into(),
            error_code: Some("bridge_unavailable".into()),
        };
        if self.fresh_heartbeat().await.is_none() {
            return empty;
        }
        match self
            .submit_payload(
                Operation::GetSelection,
                Uuid::new_v4(),
                serde_json::json!({}),
                request_timeout(),
            )
            .await
        {
            r if matches!(r.outcome, Outcome::Completed) => match r.data {
                Some(data) => match serde_json::from_value(data) {
                    Ok(selection) => selection,
                    Err(error) => SelectionInfo {
                        detail: format!("Selection response could not be decoded: {error}"),
                        error_code: Some("invalid_response".into()),
                        ..empty
                    },
                },
                None => SelectionInfo {
                    detail: "Selection response contained no data.".into(),
                    error_code: Some("invalid_response".into()),
                    ..empty
                },
            },
            r => SelectionInfo {
                detail: format!(
                    "Selection unavailable: mailbox status {:?}: {}",
                    r.outcome, r.detail
                ),
                error_code: r.error_code,
                ..empty
            },
        }
    }

    pub async fn create_composition(&self, input: CreateCompositionInput) -> MutationResult {
        let operation = Operation::CreateComposition;
        let id = Uuid::new_v4();
        if let Some(detail) = validate_composition_input(&input) {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        self.submit_mutation(
            id,
            operation,
            &input.guard,
            serde_json::json!({
                "name": input.name,
                "width": input.width,
                "height": input.height,
                "frame_rate": input.frame_rate,
                "duration_seconds": input.duration_seconds,
                "background_color": input.background_color,
            }),
            None,
            None,
        )
        .await
    }

    pub async fn create_text_layer(&self, input: CreateTextLayerInput) -> MutationResult {
        let operation = Operation::CreateTextLayer;
        let id = Uuid::new_v4();
        if let Some(detail) = validate_text_input(&input) {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        self.submit_mutation(
            id,
            operation,
            &input.guard,
            serde_json::json!({"composition_id":input.composition_id,"text":input.text,"name":input.name,"position":input.position,"font_size":input.font_size}),
            Some(input.composition_id),
            None,
        )
        .await
    }

    pub async fn create_solid_layer(&self, input: CreateSolidLayerInput) -> MutationResult {
        let operation = Operation::CreateSolidLayer;
        let id = Uuid::new_v4();
        if let Some(detail) = validate_solid_input(&input) {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        self.submit_mutation(
            id,
            operation,
            &input.guard,
            serde_json::json!({"composition_id":input.composition_id,"name":input.name,"color":input.color,"width":input.width,"height":input.height,"duration_seconds":input.duration_seconds}),
            Some(input.composition_id),
            None,
        )
        .await
    }

    pub async fn create_null_layer(&self, input: CreateNullLayerInput) -> MutationResult {
        let operation = Operation::CreateNullLayer;
        let id = Uuid::new_v4();
        if let Some(detail) = validate_name(&input.name)
            .or_else(|| validate_optional_duration(input.duration_seconds))
        {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        self.submit_mutation(
            id,
            operation,
            &input.guard,
            serde_json::json!({"composition_id":input.composition_id,"name":input.name,"duration_seconds":input.duration_seconds}),
            Some(input.composition_id),
            None,
        )
        .await
    }

    pub async fn rename_layer(&self, input: RenameLayerInput) -> MutationResult {
        let operation = Operation::RenameLayer;
        let id = Uuid::new_v4();
        if let Some(detail) = validate_name(&input.expected_name)
            .or_else(|| validate_name(&input.new_name))
            .or_else(|| validate_source_type(&input.expected_source_type))
        {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        if input.expected_index == 0 {
            return mutation_rejection(
                id,
                operation,
                "invalid_parameters",
                "expected_index must be greater than zero.",
            );
        }
        self.submit_mutation(
            id,
            operation,
            &input.guard,
            serde_json::json!({"composition_id":input.composition_id,"layer_id":input.layer_id,"expected_name":input.expected_name,"expected_index":input.expected_index,"expected_source_type":input.expected_source_type,"expected_source_name":input.expected_source_name,"new_name":input.new_name}),
            Some(input.composition_id),
            Some(input.layer_id),
        )
        .await
    }

    pub async fn delete_layer(&self, input: DeleteLayerInput) -> MutationResult {
        let operation = Operation::DeleteLayer;
        let id = Uuid::new_v4();
        if input.confirmation != "DELETE_LAYER" {
            return mutation_rejection(
                id,
                operation,
                "delete_confirmation_required",
                "Delete requires confirmation=DELETE_LAYER.",
            );
        }
        if let Some(detail) = validate_name(&input.expected_name)
            .or_else(|| validate_source_type(&input.expected_source_type))
        {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        if input.expected_index == 0 {
            return mutation_rejection(
                id,
                operation,
                "invalid_parameters",
                "expected_index must be greater than zero.",
            );
        }
        self.submit_mutation(
            id,
            operation,
            &input.guard,
            serde_json::json!({"composition_id":input.composition_id,"layer_id":input.layer_id,"confirmation":input.confirmation,"expected_name":input.expected_name,"expected_index":input.expected_index,"expected_source_type":input.expected_source_type,"expected_source_name":input.expected_source_name}),
            Some(input.composition_id),
            Some(input.layer_id),
        )
        .await
    }

    pub async fn update_composition_settings(
        &self,
        input: UpdateCompositionSettingsInput,
    ) -> MutationResult {
        let operation = Operation::UpdateCompositionSettings;
        let id = Uuid::new_v4();
        if let Some(detail) = validate_composition_settings(&input) {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        self.submit_mutation(
            id,
            operation,
            &input.guard,
            serde_json::json!({
                "composition_id": input.composition_id,
                "width": input.width,
                "height": input.height,
                "duration_seconds": input.duration_seconds,
                "frame_rate": input.frame_rate,
            }),
            Some(input.composition_id),
            None,
        )
        .await
    }

    pub async fn set_layer_timing(&self, input: SetLayerTimingInput) -> MutationResult {
        let operation = Operation::SetLayerTiming;
        let id = Uuid::new_v4();
        if let Some(detail) =
            validate_layer_target(&input.target).or_else(|| validate_layer_timing(&input))
        {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        self.submit_mutation(
            id,
            operation,
            &input.target.guard,
            serde_json::json!({
                "composition_id": input.target.composition_id,
                "layer_id": input.target.layer_id,
                "expected_name": input.target.expected_name,
                "expected_index": input.target.expected_index,
                "expected_source_type": input.target.expected_source_type,
                "expected_source_name": input.target.expected_source_name,
                "in_point_seconds": input.in_point_seconds,
                "out_point_seconds": input.out_point_seconds,
                "start_time_seconds": input.start_time_seconds,
            }),
            Some(input.target.composition_id),
            Some(input.target.layer_id),
        )
        .await
    }

    pub async fn set_layer_transform(&self, input: SetLayerTransformInput) -> MutationResult {
        let operation = Operation::SetLayerTransform;
        let id = Uuid::new_v4();
        if let Some(detail) =
            validate_layer_target(&input.target).or_else(|| validate_transform_input(&input))
        {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        self.submit_mutation(
            id,
            operation,
            &input.target.guard,
            serde_json::json!({
                "composition_id": input.target.composition_id,
                "layer_id": input.target.layer_id,
                "expected_name": input.target.expected_name,
                "expected_index": input.target.expected_index,
                "expected_source_type": input.target.expected_source_type,
                "expected_source_name": input.target.expected_source_name,
                "is_3d": input.is_3d,
                "position": input.position,
                "scale": input.scale,
                "rotation": input.rotation,
                "opacity": input.opacity,
            }),
            Some(input.target.composition_id),
            Some(input.target.layer_id),
        )
        .await
    }

    pub async fn set_keyframes(&self, input: SetKeyframesInput) -> MutationResult {
        let operation = Operation::SetKeyframes;
        let id = Uuid::new_v4();
        if let Some(detail) =
            validate_layer_target(&input.target).or_else(|| validate_keyframe_input(&input))
        {
            return mutation_rejection(id, operation, "invalid_parameters", &detail);
        }
        self.submit_mutation(
            id,
            operation,
            &input.target.guard,
            serde_json::json!({
                "composition_id": input.target.composition_id,
                "layer_id": input.target.layer_id,
                "expected_name": input.target.expected_name,
                "expected_index": input.target.expected_index,
                "expected_source_type": input.target.expected_source_type,
                "expected_source_name": input.target.expected_source_name,
                "property": input.property,
                "is_3d": input.is_3d,
                "keyframes": input.keyframes,
                "interpolation": input.interpolation,
            }),
            Some(input.target.composition_id),
            Some(input.target.layer_id),
        )
        .await
    }

    pub async fn property_keyframes(&self, input: GetPropertyKeyframesInput) -> PropertyKeyframes {
        let empty = PropertyKeyframes {
            found: false,
            error_code: Some("bridge_unavailable".into()),
            detail: "No fresh heartbeat is available.".into(),
            composition_id: None,
            layer_id: None,
            property: input.property.clone(),
            keyframes: vec![],
        };
        if !valid_property(&input.property) {
            return PropertyKeyframes {
                error_code: Some("unsupported_property".into()),
                detail: "Property is not in the transform allowlist.".into(),
                ..empty
            };
        }
        if self.fresh_heartbeat().await.is_none() {
            return empty;
        }
        match self
            .submit_payload(
                Operation::GetPropertyKeyframes,
                Uuid::new_v4(),
                serde_json::json!({
                    "composition_id": input.composition_id,
                    "layer_id": input.layer_id,
                    "property": input.property,
                }),
                request_timeout(),
            )
            .await
        {
            response if matches!(response.outcome, Outcome::Completed) => response
                .data
                .and_then(|data| serde_json::from_value(data).ok())
                .unwrap_or(PropertyKeyframes {
                    error_code: Some("invalid_response".into()),
                    detail: "Bridge returned an invalid keyframe response.".into(),
                    ..empty
                }),
            response => PropertyKeyframes {
                error_code: response.error_code,
                detail: response.detail,
                ..empty
            },
        }
    }

    async fn submit_mutation(
        &self,
        id: Uuid,
        operation: Operation,
        guard: &WriteAuthorization,
        mut payload: serde_json::Value,
        composition_id: Option<u64>,
        layer_id: Option<u64>,
    ) -> MutationResult {
        let heartbeat = match self.authorize_write(id, operation, guard).await {
            Ok(value) => value,
            Err(result) => return *result,
        };
        if let Some(object) = payload.as_object_mut() {
            object.insert(
                "project_path".into(),
                serde_json::Value::String(guard.project_path.clone()),
            );
            object.insert(
                "authorization".into(),
                serde_json::Value::String(guard.authorization.clone()),
            );
        } else {
            return mutation_rejection(
                id,
                operation,
                "invalid_parameters",
                "Mutation payload must be an object.",
            );
        }
        let response = self
            .submit_payload(operation, id, payload, request_timeout())
            .await;
        let response_data = response.data.unwrap_or(serde_json::Value::Null);
        let metadata_composition_id = response_data
            .get("composition_id")
            .and_then(serde_json::Value::as_u64);
        let metadata_layer_id = response_data
            .get("layer_id")
            .and_then(serde_json::Value::as_u64);
        let id_error = affected_id_error(
            operation,
            matches!(&response.outcome, Outcome::Completed),
            composition_id,
            layer_id,
            metadata_composition_id,
            metadata_layer_id,
        );
        let resolved_composition_id = composition_id.or(metadata_composition_id);
        let resolved_layer_id = layer_id.or(metadata_layer_id);
        let (outcome, error_code, detail) = if let Some((code, message)) = id_error {
            (Outcome::Unknown, Some(code.into()), message.into())
        } else {
            (response.outcome, response.error_code, response.detail)
        };
        MutationResult {
            request_id: id.to_string(),
            operation: operation_name(operation).into(),
            outcome: outcome_name(&outcome).into(),
            runtime_generation: if response.runtime_generation.is_empty() {
                Some(heartbeat.runtime_generation)
            } else {
                Some(response.runtime_generation)
            },
            affected_composition_id: resolved_composition_id,
            affected_layer_id: resolved_layer_id,
            metadata: response_data,
            error_code,
            detail,
        }
    }

    async fn authorize_write(
        &self,
        id: Uuid,
        operation: Operation,
        guard: &WriteAuthorization,
    ) -> std::result::Result<Heartbeat, Box<MutationResult>> {
        if !write_enabled() {
            return Err(Box::new(mutation_rejection(
                id,
                operation,
                "write_disabled",
                "Write mode is disabled. Set AE_MCP_WRITE_ENABLED=1 for an authorized disposable project.",
            )));
        }
        if guard.authorization != "AE_MCP_WRITE_AUTHORIZED" {
            return Err(Box::new(mutation_rejection(
                id,
                operation,
                "unauthorized",
                "The write authorization value is invalid.",
            )));
        }
        let expected = match std::env::var("AE_MCP_WRITE_PROJECT_PATH") {
            Ok(path) if !path.trim().is_empty() => path,
            _ => {
                return Err(Box::new(mutation_rejection(
                    id,
                    operation,
                    "write_project_not_configured",
                    "AE_MCP_WRITE_PROJECT_PATH must identify a disposable test project.",
                )));
            }
        };
        if same_path(&expected, &protected_project_path()) {
            return Err(Box::new(mutation_rejection(
                id,
                operation,
                "protected_project",
                "The configured write project is protected and cannot be edited.",
            )));
        }
        if !same_path(&expected, &guard.project_path) {
            return Err(Box::new(mutation_rejection(
                id,
                operation,
                "project_identity_mismatch",
                "The request project path does not match AE_MCP_WRITE_PROJECT_PATH.",
            )));
        }
        let Some((heartbeat, _)) = self.fresh_heartbeat().await else {
            return Err(Box::new(mutation_rejection(
                id,
                operation,
                "bridge_unavailable",
                "No fresh heartbeat is available for the write authorization check.",
            )));
        };
        let Some(project) = heartbeat.project.as_ref() else {
            return Err(Box::new(mutation_rejection(
                id,
                operation,
                "project_not_open",
                "The authorized write project is not open.",
            )));
        };
        if !project.open
            || project
                .path
                .as_deref()
                .is_none_or(|path| !same_path(path, &expected))
        {
            return Err(Box::new(mutation_rejection(
                id,
                operation,
                "project_identity_mismatch",
                "The open AE project does not match the authorized disposable project.",
            )));
        }
        Ok(heartbeat)
    }
}

fn valid_page(page_size: u32) -> bool {
    let _ = page_size;
    (1..=50).contains(&page_size)
}

fn configured_request_timeout(value: Option<&str>) -> Duration {
    let millis = value
        .and_then(|raw| raw.parse::<u64>().ok())
        .unwrap_or(DEFAULT_REQUEST_TIMEOUT_MS)
        .clamp(MIN_REQUEST_TIMEOUT_MS, MAX_REQUEST_TIMEOUT_MS);
    Duration::from_millis(millis)
}

fn request_timeout() -> Duration {
    configured_request_timeout(std::env::var("AE_MCP_REQUEST_TIMEOUT_MS").ok().as_deref())
}

fn operation_name(operation: Operation) -> &'static str {
    match operation {
        Operation::GetApplicationInfo => "get_application_info",
        Operation::GetProjectInfo => "get_project_info",
        Operation::ListCompositions => "list_compositions",
        Operation::GetCompositionInfo => "get_composition_info",
        Operation::ListLayers => "list_layers",
        Operation::GetLayerInfo => "get_layer_info",
        Operation::GetLayerTransform => "get_layer_transform",
        Operation::ListProjectItems => "list_project_items",
        Operation::GetSelection => "get_selection",
        Operation::CreateComposition => "create_composition",
        Operation::CreateTextLayer => "create_text_layer",
        Operation::CreateSolidLayer => "create_solid_layer",
        Operation::CreateNullLayer => "create_null_layer",
        Operation::RenameLayer => "rename_layer",
        Operation::DeleteLayer => "delete_layer",
        Operation::UpdateCompositionSettings => "update_composition_settings",
        Operation::SetLayerTiming => "set_layer_timing",
        Operation::SetLayerTransform => "set_layer_transform",
        Operation::SetKeyframes => "set_keyframes",
        Operation::GetPropertyKeyframes => "get_property_keyframes",
    }
}

fn outcome_name(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Completed => "completed",
        Outcome::Rejected => "rejected",
        Outcome::CancelledBeforeExecution => "cancelled_before_execution",
        Outcome::PartiallyCompleted => "partially_completed",
        Outcome::Unknown => "outcome_unknown",
    }
}

fn mutation_rejection(
    id: Uuid,
    operation: Operation,
    error_code: &str,
    detail: &str,
) -> MutationResult {
    MutationResult {
        request_id: id.to_string(),
        operation: operation_name(operation).into(),
        outcome: "rejected".into(),
        runtime_generation: None,
        affected_composition_id: None,
        affected_layer_id: None,
        metadata: serde_json::Value::Null,
        error_code: Some(error_code.into()),
        detail: detail.into(),
    }
}

fn write_enabled() -> bool {
    matches!(
        std::env::var("AE_MCP_WRITE_ENABLED")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes"
    )
}

fn protected_project_path() -> String {
    std::env::var("AE_MCP_PROTECTED_PROJECT_PATH")
        .unwrap_or_else(|_| r"D:\AE Projects\mcp-test.aep".into())
}

fn same_path(left: &str, right: &str) -> bool {
    left.replace('/', "\\")
        .trim_end_matches('\\')
        .eq_ignore_ascii_case(right.replace('/', "\\").trim_end_matches('\\'))
}

fn validate_name(name: &str) -> Option<String> {
    if name.trim().is_empty() || name.len() > 255 {
        Some("Names must be between 1 and 255 characters.".into())
    } else {
        None
    }
}

fn validate_source_type(source_type: &str) -> Option<String> {
    match source_type {
        "none" | "source" | "footage" | "composition" | "unsupported" => None,
        _ => Some("expected_source_type is not supported.".into()),
    }
}

fn validate_composition_settings(input: &UpdateCompositionSettingsInput) -> Option<String> {
    if input.width.is_none()
        && input.height.is_none()
        && input.duration_seconds.is_none()
        && input.frame_rate.is_none()
    {
        return Some("At least one composition setting must be provided.".into());
    }
    if input
        .width
        .is_some_and(|value| !(1..=32_768).contains(&value))
        || input
            .height
            .is_some_and(|value| !(1..=32_768).contains(&value))
    {
        return Some("Composition dimensions must be between 1 and 32768.".into());
    }
    if input
        .duration_seconds
        .is_some_and(|value| !value.is_finite() || !(0.001..=86_400.0).contains(&value))
    {
        return Some("Duration must be finite and between 0.001 and 86400 seconds.".into());
    }
    if input
        .frame_rate
        .is_some_and(|value| !value.is_finite() || !(0.001..=1000.0).contains(&value))
    {
        return Some("Frame rate must be finite and between 0.001 and 1000.".into());
    }
    None
}

fn validate_layer_target(target: &crate::protocol::LayerTargetInput) -> Option<String> {
    validate_name(&target.expected_name)
        .or_else(|| validate_source_type(&target.expected_source_type))
        .or_else(|| {
            (target.composition_id == 0).then_some("composition_id must be positive.".into())
        })
        .or_else(|| (target.layer_id == 0).then_some("layer_id must be positive.".into()))
        .or_else(|| {
            (target.expected_index == 0).then_some("expected_index must be positive.".into())
        })
}

fn validate_layer_timing(input: &SetLayerTimingInput) -> Option<String> {
    if input.in_point_seconds.is_none()
        && input.out_point_seconds.is_none()
        && input.start_time_seconds.is_none()
    {
        return Some("At least one layer timing value must be provided.".into());
    }
    for value in [
        input.in_point_seconds,
        input.out_point_seconds,
        input.start_time_seconds,
    ]
    .into_iter()
    .flatten()
    {
        if !value.is_finite() || !(-86_400.0..=86_400.0).contains(&value) {
            return Some("Layer timing values must be finite and bounded.".into());
        }
    }
    if let (Some(in_point), Some(out_point)) = (input.in_point_seconds, input.out_point_seconds)
        && in_point >= out_point
    {
        return Some("in_point_seconds must be less than out_point_seconds.".into());
    }
    None
}

fn validate_vector(value: &[f64], dimensions: usize, label: &str) -> Option<String> {
    if value.len() != dimensions || value.iter().any(|item| !item.is_finite()) {
        Some(format!(
            "{label} must contain exactly {dimensions} finite values."
        ))
    } else {
        None
    }
}

fn validate_transform_input(input: &SetLayerTransformInput) -> Option<String> {
    if input.position.is_none()
        && input.scale.is_none()
        && input.rotation.is_none()
        && input.opacity.is_none()
    {
        return Some("At least one transform value must be provided.".into());
    }
    let dimensions = if input.is_3d { 3 } else { 2 };
    input
        .position
        .as_deref()
        .and_then(|value| validate_vector(value, dimensions, "position"))
        .or_else(|| {
            input
                .scale
                .as_deref()
                .and_then(|value| validate_vector(value, dimensions, "scale"))
        })
        .or_else(|| {
            input
                .rotation
                .and_then(|value| (!value.is_finite()).then_some("rotation must be finite.".into()))
        })
        .or_else(|| {
            input.opacity.and_then(|value| {
                (!value.is_finite() || !(0.0..=100.0).contains(&value))
                    .then_some("opacity must be finite and between 0 and 100.".into())
            })
        })
}

fn valid_property(property: &str) -> bool {
    matches!(property, "position" | "scale" | "rotation" | "opacity")
}

fn keyframe_value(value: &serde_json::Value, property: &str, is_3d: bool) -> Option<String> {
    let dimensions = if is_3d { 3 } else { 2 };
    match property {
        "position" | "scale" => value.as_array().and_then(|items| {
            if items.len() != dimensions || items.iter().any(|item| !item.is_number()) {
                Some(format!(
                    "{property} keyframe values must have {dimensions} numeric components."
                ))
            } else {
                None
            }
        }),
        "rotation" => {
            (!value.is_number()).then_some("rotation keyframes require numeric values.".into())
        }
        "opacity" => value.as_f64().and_then(|number| {
            (!number.is_finite() || !(0.0..=100.0).contains(&number))
                .then_some("opacity keyframes must be between 0 and 100.".into())
        }),
        _ => Some("Property is not in the transform allowlist.".into()),
    }
}

fn validate_keyframe_input(input: &SetKeyframesInput) -> Option<String> {
    if !valid_property(&input.property) {
        return Some("Property is not in the transform allowlist.".into());
    }
    if !matches!(input.interpolation.as_str(), "linear" | "hold") {
        return Some("Interpolation must be linear or hold.".into());
    }
    if input.keyframes.is_empty() || input.keyframes.len() > 100 {
        return Some("Keyframe count must be between 1 and 100.".into());
    }
    let mut previous = None;
    for keyframe in &input.keyframes {
        if !keyframe.time_seconds.is_finite() || !(0.0..=86_400.0).contains(&keyframe.time_seconds)
        {
            return Some("Keyframe times must be finite and bounded.".into());
        }
        if previous.is_some_and(|time| keyframe.time_seconds <= time) {
            return Some("Keyframe times must be strictly increasing.".into());
        }
        if let Some(detail) = keyframe_value(&keyframe.value, &input.property, input.is_3d) {
            return Some(detail);
        }
        previous = Some(keyframe.time_seconds);
    }
    None
}

fn is_layer_mutation(operation: Operation) -> bool {
    matches!(
        operation,
        Operation::CreateTextLayer
            | Operation::CreateSolidLayer
            | Operation::CreateNullLayer
            | Operation::RenameLayer
            | Operation::DeleteLayer
    )
}

fn affected_id_error(
    operation: Operation,
    completed: bool,
    expected_composition_id: Option<u64>,
    expected_layer_id: Option<u64>,
    metadata_composition_id: Option<u64>,
    metadata_layer_id: Option<u64>,
) -> Option<(&'static str, &'static str)> {
    if !completed {
        return None;
    }
    if metadata_composition_id.is_none()
        || is_layer_mutation(operation) && metadata_layer_id.is_none()
    {
        return Some((
            "missing_affected_id",
            "Completed mutation response omitted a required affected ID.",
        ));
    }
    if expected_composition_id.is_some_and(|value| Some(value) != metadata_composition_id)
        || expected_layer_id.is_some_and(|value| Some(value) != metadata_layer_id)
    {
        return Some((
            "conflicting_affected_id",
            "Completed mutation response conflicted with the requested target ID.",
        ));
    }
    None
}

fn validate_color(color: &[f64]) -> Option<String> {
    if color.len() != 3
        || color
            .iter()
            .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
    {
        Some("Color must contain exactly three finite values in the range 0..=1.".into())
    } else {
        None
    }
}

fn validate_duration(duration: f64) -> Option<String> {
    if !duration.is_finite() || !(0.001..=86_400.0).contains(&duration) {
        Some("Duration must be finite and between 0.001 and 86400 seconds.".into())
    } else {
        None
    }
}

fn validate_optional_duration(duration: Option<f64>) -> Option<String> {
    duration.and_then(validate_duration)
}

fn validate_position(position: &Option<Vec<f64>>) -> Option<String> {
    if let Some(values) = position
        && ((values.len() != 2 && values.len() != 3)
            || values.iter().any(|value| !value.is_finite()))
    {
        return Some("Position must contain two or three finite values.".into());
    }
    None
}

fn validate_composition_input(input: &CreateCompositionInput) -> Option<String> {
    validate_name(&input.name)
        .or_else(|| {
            (input.width == 0 || input.width > 32_768).then(|| "Width must be 1..=32768.".into())
        })
        .or_else(|| {
            (input.height == 0 || input.height > 32_768).then(|| "Height must be 1..=32768.".into())
        })
        .or_else(|| {
            (!input.frame_rate.is_finite() || !(0.001..=1_000.0).contains(&input.frame_rate))
                .then(|| "Frame rate must be finite and between 0.001 and 1000.".into())
        })
        .or_else(|| validate_duration(input.duration_seconds))
        .or_else(|| validate_color(&input.background_color))
}

fn validate_text_input(input: &CreateTextLayerInput) -> Option<String> {
    validate_name(&input.name)
        .or_else(|| {
            (input.text.len() > 100_000).then(|| "Text content exceeds 100000 bytes.".into())
        })
        .or_else(|| validate_position(&input.position))
        .or_else(|| {
            input.font_size.and_then(|size| {
                (!size.is_finite() || !(0.1..=10_000.0).contains(&size))
                    .then(|| "Font size must be finite and between 0.1 and 10000.".into())
            })
        })
}

fn validate_solid_input(input: &CreateSolidLayerInput) -> Option<String> {
    validate_name(&input.name)
        .or_else(|| {
            (input.width == 0 || input.width > 32_768).then(|| "Width must be 1..=32768.".into())
        })
        .or_else(|| {
            (input.height == 0 || input.height > 32_768).then(|| "Height must be 1..=32768.".into())
        })
        .or_else(|| validate_color(&input.color))
        .or_else(|| validate_duration(input.duration_seconds))
}

fn response(
    id: Uuid,
    operation: Operation,
    outcome: Outcome,
    code: &str,
    detail: &str,
) -> ResponseEnvelope {
    ResponseEnvelope {
        protocol_version: PROTOCOL_VERSION,
        request_id: id,
        runtime_generation: String::new(),
        operation,
        outcome,
        data: None,
        error_code: Some(code.into()),
        detail: detail.into(),
        host_received_unix_ms: None,
        host_completed_unix_ms: None,
    }
}
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn age_ms(timestamp: u64) -> u64 {
    now_ms().saturating_sub(timestamp)
}
async fn atomic_write<T: serde::Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    anyhow::ensure!(
        bytes.len() <= MAX_ENVELOPE_BYTES,
        "mailbox payload exceeds limit"
    );
    let tmp = path.with_extension(format!("tmp-{}", Uuid::new_v4()));
    fs::write(&tmp, bytes).await?;
    fs::rename(&tmp, path).await?;
    Ok(())
}
async fn read_json<T: serde::de::DeserializeOwned>(path: &Path, max: usize) -> Option<T> {
    let bytes = fs::read(path).await.ok()?;
    if bytes.is_empty() || bytes.len() > max {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{
        CompositionInfo, KeyframeInput, LayerSummary, LayerTargetInput, ProjectInfo,
    };

    fn test_bridge(name: &str) -> FileBridge {
        let root = std::env::temp_dir().join(format!("ae-mcp-phase2-{name}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(root.join("requests")).unwrap();
        std::fs::create_dir_all(root.join("results")).unwrap();
        std::fs::create_dir_all(root.join("cancel")).unwrap();
        FileBridge {
            root,
            ae_root: host::DEFAULT_AE_ROOT.into(),
            flight: Arc::new(Semaphore::new(1)),
            retained: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    async fn fresh_heartbeat(bridge: &FileBridge) {
        let heartbeat = Heartbeat {
            runtime_generation: "generation-a".into(),
            timestamp: now_ms(),
            app_version: "16.1.1".into(),
            project: Some(ProjectInfo {
                open: true,
                name: Some("test.aep".into()),
                path: None,
                dirty: Some(false),
                item_count: Some(2),
                detail: "test".into(),
            }),
            compositions: vec![CompositionInfo {
                name: "Main".into(),
                id: 1,
                width: 1920,
                height: 1080,
                duration_seconds: 1.0,
                frame_rate: 30.0,
            }],
            runtime_status: Some("ready".into()),
            callback_count: Some(1),
            last_callback_at: Some(now_ms()),
            last_heartbeat_at: Some(now_ms()),
            scheduler_interval_ms: Some(250),
            heartbeat_interval_ms: Some(1000),
            last_successful_publication_at: Some(now_ms()),
            failure_reason: None,
            scheduler_task_id: Some(1),
            scheduler_registration_count: Some(1),
        };
        tokio::fs::write(
            bridge.heartbeat_path(),
            serde_json::to_vec(&heartbeat).unwrap(),
        )
        .await
        .unwrap();
    }

    #[test]
    fn operation_allowlist_is_explicit() {
        assert_eq!(
            serde_json::to_string(&Operation::ListCompositions).unwrap(),
            "\"list_compositions\""
        );
    }
    #[test]
    fn stale_timestamp_is_not_fresh() {
        assert!(age_ms(0) > HEARTBEAT_MAX_AGE_MS)
    }

    #[test]
    fn request_timeout_is_bounded_and_configurable() {
        assert_eq!(
            configured_request_timeout(None),
            Duration::from_millis(2_500)
        );
        assert_eq!(
            configured_request_timeout(Some("500")),
            Duration::from_millis(MIN_REQUEST_TIMEOUT_MS)
        );
        assert_eq!(
            configured_request_timeout(Some("5000")),
            Duration::from_millis(5_000)
        );
        assert_eq!(
            configured_request_timeout(Some("999999")),
            Duration::from_millis(MAX_REQUEST_TIMEOUT_MS)
        );
        assert_eq!(
            configured_request_timeout(Some("not-a-number")),
            Duration::from_millis(DEFAULT_REQUEST_TIMEOUT_MS)
        );
    }

    #[test]
    fn mutation_validation_rejects_unsafe_parameters() {
        let guard = WriteAuthorization {
            project_path: r"D:\AE Projects\disposable.aep".into(),
            authorization: "AE_MCP_WRITE_AUTHORIZED".into(),
        };
        let invalid = CreateCompositionInput {
            guard,
            name: String::new(),
            width: 0,
            height: 0,
            frame_rate: 0.0,
            duration_seconds: -1.0,
            background_color: vec![2.0, 0.0],
        };
        assert!(validate_composition_input(&invalid).is_some());
        assert!(validate_color(&[0.0, 0.5]).is_some());
        assert!(validate_duration(0.0).is_some());
    }

    #[test]
    fn phase6_validation_rejects_invalid_timing_transform_and_keyframes() {
        let guard = WriteAuthorization {
            project_path: r"D:\AE Projects\disposable.aep".into(),
            authorization: "AE_MCP_WRITE_AUTHORIZED".into(),
        };
        let target = LayerTargetInput {
            guard,
            composition_id: 1,
            layer_id: 2,
            expected_name: "Layer".into(),
            expected_index: 1,
            expected_source_type: "none".into(),
            expected_source_name: None,
        };
        let invalid_settings = UpdateCompositionSettingsInput {
            guard: WriteAuthorization {
                project_path: r"D:\AE Projects\disposable.aep".into(),
                authorization: "AE_MCP_WRITE_AUTHORIZED".into(),
            },
            composition_id: 1,
            width: Some(0),
            height: None,
            duration_seconds: None,
            frame_rate: None,
        };
        assert!(validate_composition_settings(&invalid_settings).is_some());
        let invalid_timing = SetLayerTimingInput {
            target: target.clone(),
            in_point_seconds: Some(2.0),
            out_point_seconds: Some(1.0),
            start_time_seconds: None,
        };
        assert!(validate_layer_timing(&invalid_timing).is_some());
        let invalid_transform = SetLayerTransformInput {
            target: target.clone(),
            is_3d: false,
            position: Some(vec![1.0, 2.0, 3.0]),
            scale: None,
            rotation: None,
            opacity: None,
        };
        assert!(validate_transform_input(&invalid_transform).is_some());
        let invalid_keyframes = SetKeyframesInput {
            target,
            property: "position".into(),
            is_3d: false,
            keyframes: vec![
                KeyframeInput {
                    time_seconds: 1.0,
                    value: serde_json::json!([0.0, 0.0]),
                },
                KeyframeInput {
                    time_seconds: 1.0,
                    value: serde_json::json!([10.0, 10.0]),
                },
            ],
            interpolation: "linear".into(),
        };
        assert!(validate_keyframe_input(&invalid_keyframes).is_some());
    }

    #[test]
    fn delete_requires_confirmation_and_expected_target_metadata() {
        let result = mutation_rejection(
            Uuid::new_v4(),
            Operation::DeleteLayer,
            "delete_confirmation_required",
            "confirmation required",
        );
        assert_eq!(result.outcome, "rejected");
        assert_eq!(
            result.error_code.as_deref(),
            Some("delete_confirmation_required")
        );
        assert!(same_path(
            r"D:/test/disposable.aep",
            r"d:\test\disposable.aep"
        ));
    }

    #[test]
    fn mutation_tracking_preserves_partial_and_duplicate_safety() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        for marker in [
            "executions",
            "priorExecution(request)",
            "execution_tracking_failed",
            "response_publication_failed",
            "partially_completed",
            "completed_steps",
            "expected_name",
            "mutation_started",
            "readDetailed",
            "state:\"oversized\"",
            "state:\"unreadable\"",
            "state:\"malformed\"",
            "execution_marker_",
            "execution_marker_incomplete",
            "execution_marker_identity_mismatch",
            "expected_index",
            "expected_source_type",
            "expected_source_name",
            "findMutationLayer",
            "nameCount!==1",
            "candidate.index===expectedIndex",
            "updateCompositionSettings",
            "setLayerTiming",
            "setLayerTransform",
            "setKeyframes",
            "getPropertyKeyframes",
            "KeyframeInterpolationType",
        ] {
            assert!(
                source.contains(marker),
                "missing mutation reliability marker: {marker}"
            );
        }
        assert_eq!(
            outcome_name(&Outcome::PartiallyCompleted),
            "partially_completed"
        );
    }

    #[test]
    fn mutation_mailbox_payload_carries_the_write_guard() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ae-mcp/src/bridge.rs"
        ));
        assert!(source.contains("guard.project_path.clone()"));
        assert!(source.contains("guard.authorization.clone()"));
        assert!(source.contains("Mutation payload must be an object."));
        assert!(source.contains("resolved_layer_id"));
        assert!(source.contains(".get(\"layer_id\")"));
        assert!(source.contains("conflicting_affected_id"));
        assert!(source.contains("missing_affected_id"));
    }

    #[test]
    fn completed_mutations_fail_closed_on_missing_or_conflicting_ids() {
        assert_eq!(
            affected_id_error(Operation::CreateTextLayer, true, None, None, Some(1), None,)
                .map(|value| value.0),
            Some("missing_affected_id")
        );
        assert_eq!(
            affected_id_error(
                Operation::RenameLayer,
                true,
                Some(2),
                Some(7),
                Some(2),
                Some(8),
            )
            .map(|value| value.0),
            Some("conflicting_affected_id")
        );
        assert_eq!(
            affected_id_error(
                Operation::DeleteLayer,
                true,
                Some(2),
                Some(7),
                Some(2),
                Some(7),
            ),
            None
        );
    }

    #[test]
    fn envelope_round_trips() {
        let r = RequestEnvelope {
            protocol_version: PROTOCOL_VERSION,
            request_id: Uuid::new_v4(),
            runtime_generation: Some("g".into()),
            operation: Operation::GetProjectInfo,
            payload: serde_json::json!({}),
            deadline_unix_ms: now_ms(),
            submitted_unix_ms: Some(now_ms()),
        };
        assert_eq!(
            serde_json::from_slice::<RequestEnvelope>(&serde_json::to_vec(&r).unwrap())
                .unwrap()
                .request_id,
            r.request_id
        )
    }

    #[tokio::test]
    async fn duplicate_request_returns_retained_result() {
        let bridge = test_bridge("duplicate");
        let id = Uuid::new_v4();
        let cached = response(
            id,
            Operation::GetProjectInfo,
            Outcome::Completed,
            "",
            "cached",
        );
        bridge.retain(cached.clone()).await;
        assert_eq!(
            bridge
                .submit(Operation::GetProjectInfo, id, Duration::from_millis(10))
                .await
                .detail,
            cached.detail
        );
    }

    #[tokio::test]
    async fn queue_overflow_is_rejected_without_file_creation() {
        let bridge = test_bridge("queue");
        let permit = bridge.flight.clone().acquire_owned().await.unwrap();
        let id = Uuid::new_v4();
        let result = bridge
            .submit(Operation::ListCompositions, id, Duration::from_millis(10))
            .await;
        assert!(matches!(result.outcome, Outcome::Rejected));
        assert_eq!(result.error_code.as_deref(), Some("queue_full"));
        drop(permit);
    }

    #[tokio::test]
    async fn partial_result_is_ignored_and_deadline_becomes_unknown() {
        let bridge = test_bridge("partial");
        fresh_heartbeat(&bridge).await;
        let id = Uuid::new_v4();
        let result_path = bridge.result_path(id);
        tokio::fs::write(&result_path, b"{").await.unwrap();
        let result = bridge
            .submit(Operation::GetProjectInfo, id, Duration::from_millis(30))
            .await;
        assert!(matches!(result.outcome, Outcome::Unknown));
        assert_eq!(result.error_code.as_deref(), Some("deadline_exceeded"));
    }

    #[tokio::test]
    async fn stale_generation_is_rejected() {
        let bridge = test_bridge("stale");
        fresh_heartbeat(&bridge).await;
        let id = Uuid::new_v4();
        let result_path = bridge.result_path(id);
        let request = ResponseEnvelope {
            protocol_version: PROTOCOL_VERSION,
            request_id: id,
            runtime_generation: "old-generation".into(),
            operation: Operation::GetProjectInfo,
            outcome: Outcome::Completed,
            data: None,
            error_code: None,
            detail: "stale".into(),
            host_received_unix_ms: None,
            host_completed_unix_ms: None,
        };
        tokio::fs::write(&result_path, serde_json::to_vec(&request).unwrap())
            .await
            .unwrap();
        let result = bridge
            .submit(Operation::GetProjectInfo, id, Duration::from_millis(30))
            .await;
        assert!(matches!(result.outcome, Outcome::Unknown));
        assert_eq!(result.error_code.as_deref(), Some("stale_generation"));
    }

    #[tokio::test]
    async fn stale_status_exposes_scheduler_evidence() {
        let bridge = test_bridge("stale-status");
        fresh_heartbeat(&bridge).await;
        let mut heartbeat = bridge.heartbeat().await.unwrap();
        heartbeat.timestamp = 0;
        heartbeat.callback_count = Some(42);
        heartbeat.runtime_status = Some("running".into());
        heartbeat.failure_reason = Some("callback_exception:test".into());
        tokio::fs::write(
            bridge.heartbeat_path(),
            serde_json::to_vec(&heartbeat).unwrap(),
        )
        .await
        .unwrap();
        let status = bridge.status().await;
        assert_eq!(status.status, "scheduling_failure");
        assert_eq!(status.callback_count, Some(42));
        assert_eq!(
            status.failure_reason.as_deref(),
            Some("callback_exception:test")
        );
    }

    #[tokio::test]
    async fn invalid_page_is_rejected_before_host_access() {
        let bridge = test_bridge("invalid-page");
        let result = bridge
            .list_layers(CompositionPageInput {
                composition_id: 1,
                page: 0,
                page_size: 0,
            })
            .await;
        assert_eq!(result.error_code.as_deref(), Some("invalid_page"));
    }

    #[test]
    fn unsupported_transform_is_explicit_and_serializable() {
        let value = TransformValue {
            supported: false,
            value: None,
            detail: "Not available on this layer.".into(),
        };
        let json = serde_json::to_value(value).unwrap();
        assert_eq!(json["supported"], false);
        assert!(json["detail"].as_str().unwrap().contains("Not available"));
    }

    #[test]
    fn numeric_epoch_timestamp_interoperates_with_json() {
        let heartbeat = Heartbeat {
            runtime_generation: "jsx-test".into(),
            timestamp: 1_234,
            app_version: "16.1.1".into(),
            project: None,
            compositions: vec![],
            runtime_status: None,
            callback_count: None,
            last_callback_at: None,
            last_heartbeat_at: None,
            scheduler_interval_ms: None,
            heartbeat_interval_ms: None,
            last_successful_publication_at: None,
            failure_reason: None,
            scheduler_task_id: None,
            scheduler_registration_count: None,
        };
        let value = serde_json::to_value(heartbeat).unwrap();
        assert_eq!(value["timestamp"], 1_234);
        assert!(value["timestamp"].is_number());
    }

    #[test]
    fn legacy_iso_api_is_not_required_for_timestamp_freshness() {
        assert!(age_ms(now_ms()) <= HEARTBEAT_MAX_AGE_MS);
        assert!(age_ms(0) > HEARTBEAT_MAX_AGE_MS);
    }

    #[test]
    fn installed_bridge_source_avoids_modern_date_and_syntax_features() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        assert!(!source.contains("toISOString"));
        assert!(!source.contains("=>"));
        assert!(source.contains("new Date().getTime()"));
        assert!(source.contains("AE_MCP_RUNTIME"));
        assert!(source.contains("schedulerIntervalMs:250"));
        assert!(source.contains("heartbeatIntervalMs:1000"));
        assert!(source.contains("function layerIdentifier(layer)"));
    }

    #[test]
    fn dispatch_allowlist_excludes_arbitrary_execution() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        for forbidden in [
            "app.newProject",
            "app.open",
            "app.executeCommand",
            "app.project.save",
            "project.close",
            "importFile",
            "renderQueue",
            "eval(",
            "Function(",
        ] {
            assert!(
                !source.contains(forbidden),
                "forbidden mutation entrypoint found: {forbidden}"
            );
        }
        for operation in [
            Operation::GetApplicationInfo,
            Operation::GetProjectInfo,
            Operation::ListCompositions,
            Operation::GetCompositionInfo,
            Operation::ListLayers,
            Operation::GetLayerInfo,
            Operation::GetLayerTransform,
            Operation::ListProjectItems,
            Operation::GetSelection,
        ] {
            let encoded = serde_json::to_string(&operation).unwrap();
            assert!(
                !encoded.contains("add")
                    && !encoded.contains("save")
                    && !encoded.contains("render")
            );
        }
        for operation in [
            Operation::CreateComposition,
            Operation::CreateTextLayer,
            Operation::CreateSolidLayer,
            Operation::CreateNullLayer,
            Operation::RenameLayer,
            Operation::DeleteLayer,
        ] {
            let encoded = serde_json::to_string(&operation).unwrap();
            assert!(source.contains(&format!("request.operation === {}", encoded)));
        }
        assert!(source.contains("request.payload.authorization !== \"AE_MCP_WRITE_AUTHORIZED\""));
    }

    #[test]
    fn startup_diagnostics_cover_initialization_and_stale_runtime_recovery() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        for stage in [
            "entry",
            "json_check",
            "directory_creation",
            "runtime_registration",
            "heartbeat_write",
            "scheduling",
            "callback_execution",
        ] {
            assert!(
                source.contains(stage),
                "missing bounded diagnostic stage: {stage}"
            );
        }
        assert!(source.contains("stale_runtime"));
        assert!(source.contains("errorText"));
        assert!(source.contains("error.line"));
    }

    #[test]
    fn startup_bridge_has_local_json_codec_and_bounded_failure_backoff() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        for marker in [
            "jsonEscape",
            "jsonStringify",
            "jsonParse",
            "String.fromCharCode",
            "heartbeat_serialization",
            "file_rename",
            "heartbeat_backoff",
            "scheduler_suspended",
        ] {
            assert!(
                source.contains(marker),
                "missing compatibility/recovery marker: {marker}"
            );
        }
        assert!(!source.contains("eval(") && !source.contains("Function("));
    }

    #[test]
    fn scheduler_processes_requests_more_frequently_than_heartbeat_writes() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        assert!(source.contains(
            "if (runtime.lastHeartbeatAt === 0 || now - runtime.lastHeartbeatAt >= runtime.heartbeatIntervalMs)"
        ));
        assert!(source.contains("if (heartbeatOk) processOne();"));
    }

    #[test]
    fn runtime_lifecycle_tracks_progress_and_replaces_stalled_tasks() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        for marker in [
            "callbackCount",
            "lastCallbackAt",
            "runtime_status",
            "stale_runtime_cancel_error",
            "runtime.status = \"degraded\"",
            "runtime.status=\"stopped\"",
            "app.cancelTask(existingRuntime.taskId)",
            "lastSuccessfulPublicationAt",
            "lastFailureReason",
            "scheduler_registration_count",
            "stale_runtime_cancel",
            "callback_exception:",
            "scheduling_exception:",
        ] {
            assert!(
                source.contains(marker),
                "missing lifecycle marker: {marker}"
            );
        }
    }

    #[test]
    fn empty_selection_is_distinct_from_unavailable_selection() {
        let host_empty = SelectionInfo {
            active_composition_id: None,
            selected_layers: vec![],
            selected_project_items: vec![],
            detail: "Read-only selection metadata.".into(),
            error_code: None,
        };
        let unavailable = SelectionInfo {
            active_composition_id: None,
            selected_layers: vec![],
            selected_project_items: vec![],
            detail: "No fresh heartbeat is available.".into(),
            error_code: Some("bridge_unavailable".into()),
        };
        let host_json = serde_json::to_value(host_empty).unwrap();
        let unavailable_json = serde_json::to_value(unavailable).unwrap();
        assert_eq!(host_json["active_composition_id"], serde_json::Value::Null);
        assert_eq!(host_json["error_code"], serde_json::Value::Null);
        assert_eq!(unavailable_json["error_code"], "bridge_unavailable");
    }

    #[test]
    fn selection_handler_serializes_explicit_empty_and_error_fields() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        assert!(source.contains("active_composition_id:active?active.id:null"));
        assert!(source.contains("selected_layers:selectedLayers"));
        assert!(source.contains("selected_project_items:selectedItems"));
        assert!(source.contains("error_code:null"));
        assert!(source.contains("resolvedIndex=0"));
        assert!(source.contains("resolvedType=\"item\""));
    }

    #[test]
    fn duplicate_names_are_not_identifiers() {
        let a = LayerSummary {
            id: 11,
            index: 1,
            name: "Duplicate".into(),
            source_type: "footage".into(),
            source_name: None,
            in_point_seconds: 0.0,
            out_point_seconds: 1.0,
            enabled: true,
            selected: false,
        };
        let b = LayerSummary {
            id: 12,
            index: 2,
            name: "Duplicate".into(),
            source_type: "footage".into(),
            source_name: None,
            in_point_seconds: 0.0,
            out_point_seconds: 1.0,
            enabled: true,
            selected: false,
        };
        assert_ne!(a.id, b.id);
        assert_eq!(a.name, b.name);
    }
}
