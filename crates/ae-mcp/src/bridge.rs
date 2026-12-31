use crate::{
    host,
    protocol::{
        ApplicationInfo, CompositionList, ConnectionStatus, Heartbeat, MAX_COMPOSITIONS,
        MAX_ENVELOPE_BYTES, Operation, Outcome, PROTOCOL_VERSION, ProjectInfo, RequestEnvelope,
        ResponseEnvelope,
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

const REQUEST_TIMEOUT: Duration = Duration::from_millis(750);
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
        let age = age_ms(&hb.timestamp);
        (age <= HEARTBEAT_MAX_AGE_MS).then_some((hb, age))
    }

    pub async fn submit(
        &self,
        operation: Operation,
        request_id: Uuid,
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
            payload: serde_json::json!({}),
            deadline_unix_ms: now_ms() + deadline.as_millis() as u64,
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
        match self.fresh_heartbeat().await { Some((hb,age))=>ConnectionStatus{server_running:true,after_effects_process_detected:process,bridge_connected:true,bridge_responsive:true,status:if self.flight.available_permits()==0{"busy"}else{"ready"}.into(),heartbeat_age_ms:Some(age),runtime_generation:Some(hb.runtime_generation),detail:"Live heartbeat is fresh; mailbox requests are single-flight.".into()},None=>ConnectionStatus{server_running:true,after_effects_process_detected:process,bridge_connected:false,bridge_responsive:false,status:if process&&self.heartbeat_path().exists(){"stale"}else if process{"connecting"}else{"disconnected"}.into(),heartbeat_age_ms:None,runtime_generation:None,detail:if process{"AfterFX.exe is running, but no fresh heartbeat is available. Treat interrupted work as outcome_unknown; do not replay it."}else{"AfterFX.exe is not running and no fresh heartbeat is available."}.into()}}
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
            .submit(Operation::GetProjectInfo, Uuid::new_v4(), REQUEST_TIMEOUT)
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
            .submit(Operation::ListCompositions, Uuid::new_v4(), REQUEST_TIMEOUT)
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
    }
}
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn age_ms(timestamp: &str) -> u64 {
    chrono::DateTime::parse_from_rfc3339(timestamp)
        .ok()
        .map(|t| {
            chrono::Utc::now()
                .signed_duration_since(t.with_timezone(&chrono::Utc))
                .num_milliseconds()
                .max(0) as u64
        })
        .unwrap_or(u64::MAX)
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
    use crate::protocol::{CompositionInfo, ProjectInfo};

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
            timestamp: chrono::Utc::now().to_rfc3339(),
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
        assert!(age_ms("not-a-date") > HEARTBEAT_MAX_AGE_MS)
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
}
