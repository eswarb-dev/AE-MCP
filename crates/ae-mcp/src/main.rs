#![deny(clippy::all)]

mod bridge;
mod host;
mod protocol;
mod server;

use std::sync::Arc;

use anyhow::Result;
use rmcp::{ServiceExt, transport::stdio};
use server::AeServer;

#[tokio::main]
async fn main() -> Result<()> {
    // Stdio is the MCP protocol stream. Diagnostics must go to stderr.
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "ae_mcp=info".into()))
        .with_ansi(false)
        .with_writer(std::io::stderr)
        .init();

    let server = AeServer::new(Arc::new(bridge::FileBridge::from_environment()?));
    let service = server.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
