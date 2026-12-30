//! MCP adapter for a running APrint Studio.
//!
//! Three tools: `query`, `command`, and `view`. The studio owns the session
//! and the desk. This crate only speaks JSON-RPC.

mod local;
mod memory;
mod server;

pub use local::LocalMcp;
pub use memory::MemoryAgent;

use std::net::SocketAddr;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use aprint_host::{AgentCall, AgentClient, AgentReply};

pub use aprint_host::AGENT_PORT;
pub use server::AprintMcp;

/// How long a tool waits for the UI thread, including a screenshot or an export.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(120);

/// Shared caller used by the MCP handler.
pub trait AgentBackend: Send + Sync {
    fn call(&self, call: AgentCall) -> AgentReply;
}

impl AgentBackend for AgentClient {
    fn call(&self, call: AgentCall) -> AgentReply {
        AgentClient::call(self, call, CALL_TIMEOUT)
    }
}

/// Serves MCP on standard input and output. Returns once the input is closed.
pub fn serve_stdio(backend: Arc<dyn AgentBackend>) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let running =
            rmcp::ServiceExt::serve(AprintMcp::new(backend), rmcp::transport::stdio()).await?;
        running.waiting().await?;
        Ok(())
    })
}

/// Running HTTP listener. Dropping it asks the server to stop.
pub struct McpServer {
    shutdown: tokio_util::sync::CancellationToken,
    thread: Option<JoinHandle<()>>,
    pub addr: SocketAddr,
}

impl McpServer {
    /// Binds `127.0.0.1:port` and serves Streamable HTTP at `/mcp`.
    pub fn start_http(backend: Arc<dyn AgentBackend>, port: u16) -> anyhow::Result<Self> {
        let shutdown = tokio_util::sync::CancellationToken::new();
        let token = shutdown.clone();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = thread::Builder::new()
            .name("aprint-mcp".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(err) => {
                        let _ = ready_tx.send(Err(anyhow::anyhow!(err)));
                        return;
                    }
                };
                runtime.block_on(async move {
                    if let Err(err) = server::serve_http(backend, port, token, ready_tx).await {
                        tracing::error!("MCP server stopped: {err}");
                    }
                });
            })?;
        let addr = ready_rx
            .recv()
            .map_err(|_| anyhow::anyhow!("MCP server failed to start"))??;
        Ok(Self {
            shutdown,
            thread: Some(thread),
            addr,
        })
    }

    pub fn stop(mut self) {
        self.shutdown.cancel();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for McpServer {
    fn drop(&mut self) {
        self.shutdown.cancel();
    }
}

/// True when nothing accepts a TCP connection on `127.0.0.1:port`.
pub fn port_is_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}
