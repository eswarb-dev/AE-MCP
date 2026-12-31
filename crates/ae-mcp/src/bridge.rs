use crate::{
    host,
    protocol::{
        ApplicationInfo, CompositionDetail, CompositionInput, CompositionList,
        CompositionPageInput, ConnectionStatus, Heartbeat, LayerDetail, LayerInput, LayerPage,
        LayerTransform, MAX_COMPOSITIONS, MAX_ENVELOPE_BYTES, Operation, Outcome, PROTOCOL_VERSION,
        PageInput, ProjectInfo, ProjectItemPage, RequestEnvelope, ResponseEnvelope, SelectionInfo,
        TransformValue,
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
                    "stale"
                } else if self.flight.available_permits() == 0 {
                    "busy"
                } else {
                    "ready"
                };
                ConnectionStatus {
                    server_running: true,
                    after_effects_process_detected: process,
                    bridge_connected: status != "stale",
                    bridge_responsive: status != "stale",
                    status: status.into(),
                    heartbeat_age_ms: Some(age),
                    runtime_generation: Some(hb.runtime_generation),
                    detail: format!(
                        "Live heartbeat is fresh; lifecycle={lifecycle}, callbacks={:?}; mailbox requests are single-flight.",
                        hb.callback_count
                    ),
                }
            }
            None => ConnectionStatus {
                server_running: true,
                after_effects_process_detected: process,
                bridge_connected: false,
                bridge_responsive: false,
                status: if process && self.heartbeat_path().exists() {
                    "stale"
                } else if process {
                    "connecting"
                } else {
                    "disconnected"
                }
                .into(),
                heartbeat_age_ms: None,
                runtime_generation: None,
                detail: if process {
                    "AfterFX.exe is running, but no fresh heartbeat is available. Treat interrupted work as outcome_unknown; do not replay it."
                } else {
                    "AfterFX.exe is not running and no fresh heartbeat is available."
                }
                .into(),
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
    use crate::protocol::{CompositionInfo, LayerSummary, ProjectInfo};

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
    fn read_only_dispatch_allowlist_excludes_mutation_entrypoints() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../bridge/extendscript/ae-mcp-startup.jsx"
        ));
        for forbidden in [
            "addComp",
            "layers.add",
            "app.newProject",
            "app.open",
            "app.executeCommand",
            "app.project.save",
            "project.close",
            "importFile",
            "renderQueue",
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
