use crate::{
    host,
    protocol::{
        ApplicationInfo, CompositionList, ConnectionStatus, Heartbeat, MAX_COMPOSITIONS,
        ProjectInfo,
    },
};
use anyhow::Result;
use std::path::{Path, PathBuf};
use tokio::fs;

#[derive(Debug, Clone)]
pub struct FileBridge {
    pub root: PathBuf,
    pub ae_root: String,
}

impl FileBridge {
    pub fn from_environment() -> Result<Self> {
        let root = std::env::var_os("AE_MCP_BRIDGE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("ae-mcp"));
        std::fs::create_dir_all(&root)?;
        Ok(Self {
            root,
            ae_root: std::env::var("AE_MCP_AE_ROOT")
                .unwrap_or_else(|_| host::DEFAULT_AE_ROOT.into()),
        })
    }
    fn heartbeat_path(&self) -> PathBuf {
        self.root.join("heartbeat.json")
    }
    async fn heartbeat(&self) -> Option<Heartbeat> {
        read_json(&self.heartbeat_path()).await
    }
    async fn fresh_heartbeat(&self) -> Option<(Heartbeat, u64)> {
        let hb = self.heartbeat().await?;
        let age = UtcNow::age_ms(hb.timestamp.clone());
        (age <= 2_000).then_some((hb, age))
    }
    pub async fn status(&self) -> ConnectionStatus {
        let process = host::process_detected();
        match self.fresh_heartbeat().await {
            Some((hb, age)) => ConnectionStatus {
                server_running: true,
                after_effects_process_detected: process,
                bridge_connected: true,
                bridge_responsive: true,
                status: "responsive".into(),
                heartbeat_age_ms: Some(age),
                runtime_generation: Some(hb.runtime_generation),
                detail: "Live heartbeat is fresh.".into(),
            },
            None => ConnectionStatus {
                server_running: true,
                after_effects_process_detected: process,
                bridge_connected: false,
                bridge_responsive: false,
                status: if process {
                    "host_detected_bridge_unavailable"
                } else {
                    "after_effects_unavailable"
                }
                .into(),
                heartbeat_age_ms: None,
                runtime_generation: None,
                detail: if process {
                    "AfterFX.exe is running, but no fresh AE-MCP heartbeat was found."
                } else {
                    "AfterFX.exe is not running and no fresh AE-MCP heartbeat was found."
                }
                .into(),
            },
        }
    }
    pub async fn app_info(&self) -> ApplicationInfo {
        let path = host::find_afterfx(&self.ae_root);
        let hb = self.fresh_heartbeat().await.map(|x| x.0);
        ApplicationInfo { version: path.as_deref().and_then(host::file_version), executable: path.map(|p| p.to_string_lossy().into_owned()), process_detected: host::process_detected(), bridge_responsive: hb.is_some(), host_metadata: hb.map_or_else(|| serde_json::json!({"bridge":"not_installed_or_not_responsive"}), |h| serde_json::json!({"runtime_generation":h.runtime_generation,"app_version":h.app_version})) }
    }
    pub async fn project_info(&self) -> ProjectInfo {
        self.heartbeat()
            .await
            .and_then(|h| h.project)
            .unwrap_or(ProjectInfo {
                open: false,
                name: None,
                path: None,
                dirty: None,
                item_count: None,
                detail: "No live bridge project metadata is available.".into(),
            })
    }
    pub async fn compositions(&self) -> CompositionList {
        match self.heartbeat().await {
            Some(h) => {
                let truncated = h.compositions.len() > MAX_COMPOSITIONS;
                CompositionList {
                    project_open: h.project.as_ref().is_some_and(|p| p.open),
                    compositions: h.compositions.into_iter().take(MAX_COMPOSITIONS).collect(),
                    truncated,
                    detail: "Read from the live bridge heartbeat.".into(),
                }
            }
            None => CompositionList {
                project_open: false,
                compositions: vec![],
                truncated: false,
                detail: "No live bridge heartbeat is available.".into(),
            },
        }
    }
}

struct UtcNow;
impl UtcNow {
    fn age_ms(t: String) -> u64 {
        let Some(parsed) = chrono::DateTime::parse_from_rfc3339(&t).ok() else {
            return u64::MAX;
        };
        chrono::Utc::now()
            .signed_duration_since(parsed.with_timezone(&chrono::Utc))
            .num_milliseconds()
            .max(0) as u64
    }
}
async fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = fs::read(path).await.ok()?;
    if bytes.len() > 1024 * 1024 {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}
