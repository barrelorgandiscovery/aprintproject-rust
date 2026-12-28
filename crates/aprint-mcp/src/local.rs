//! In-process MCP server and client, joined by a memory pipe.
//!
//! The studio assistant uses this channel. HTTP stays optional, for `--mcp`.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rmcp::model::CallToolRequestParams;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{json, Value};

use crate::server::AprintMcp;
use crate::AgentBackend;

/// How long a blocking tool call waits for the in-process server.
const CALL_TIMEOUT: Duration = Duration::from_secs(120);

enum Job {
    Call {
        name: String,
        arguments: Value,
        reply: Sender<Result<String, String>>,
    },
    Stop,
}

struct LocalInner {
    jobs: Mutex<Sender<Job>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// Client for the studio MCP server running in this process.
#[derive(Clone)]
pub struct LocalMcp {
    inner: Arc<LocalInner>,
}

impl LocalMcp {
    /// Starts the MCP server on a memory pipe and connects a client to it.
    pub fn start(backend: Arc<dyn AgentBackend>) -> anyhow::Result<Self> {
        let (job_tx, job_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("aprint-mcp-local".into())
            .spawn(move || run_local(backend, job_rx, ready_tx))?;
        ready_rx
            .recv()
            .map_err(|_| anyhow::anyhow!("internal MCP failed to start"))??;
        Ok(Self {
            inner: Arc::new(LocalInner {
                jobs: Mutex::new(job_tx),
                thread: Mutex::new(Some(thread)),
            }),
        })
    }

    /// Calls one MCP tool and returns the text content.
    pub fn call_tool(&self, name: &str, arguments: &Value) -> Result<String, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.inner
            .jobs
            .lock()
            .map_err(|_| "internal MCP is closed".to_string())?
            .send(Job::Call {
                name: name.to_string(),
                arguments: arguments.clone(),
                reply: reply_tx,
            })
            .map_err(|_| "internal MCP is closed".to_string())?;
        reply_rx
            .recv_timeout(CALL_TIMEOUT)
            .map_err(|_| "internal MCP did not answer in time".to_string())?
    }
}

impl Drop for LocalInner {
    fn drop(&mut self) {
        if let Ok(jobs) = self.jobs.lock() {
            let _ = jobs.send(Job::Stop);
        }
        if let Ok(mut thread) = self.thread.lock() {
            if let Some(thread) = thread.take() {
                let _ = thread.join();
            }
        }
    }
}

fn run_local(
    backend: Arc<dyn AgentBackend>,
    jobs: Receiver<Job>,
    ready: Sender<anyhow::Result<()>>,
) {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            let _ = ready.send(Err(anyhow::anyhow!(err)));
            return;
        }
    };
    runtime.block_on(async move {
        let (server_io, client_io) = tokio::io::duplex(64 * 1024);
        let server = AprintMcp::new(backend);
        tokio::spawn(async move {
            match server.serve(server_io).await {
                Ok(running) => {
                    if let Err(err) = running.waiting().await {
                        tracing::error!("internal MCP server stopped: {err}");
                    }
                }
                Err(err) => tracing::error!("internal MCP server failed: {err}"),
            }
        });
        let client = match ().serve(client_io).await {
            Ok(client) => client,
            Err(err) => {
                let _ = ready.send(Err(anyhow::anyhow!(err)));
                return;
            }
        };
        let _ = ready.send(Ok(()));
        loop {
            let job = match jobs.recv() {
                Ok(job) => job,
                Err(_) => break,
            };
            match job {
                Job::Call {
                    name,
                    arguments,
                    reply,
                } => {
                    let result = call_tool(&client, &name, &arguments).await;
                    let _ = reply.send(result);
                }
                Job::Stop => break,
            }
        }
        let _ = client.cancel().await;
    });
}

async fn call_tool(
    client: &rmcp::service::RunningService<RoleClient, ()>,
    name: &str,
    arguments: &Value,
) -> Result<String, String> {
    let mut params = CallToolRequestParams::new(name.to_string());
    if let Some(object) = arguments.as_object() {
        params = params.with_arguments(object.clone());
    }
    let result = client
        .call_tool(params)
        .await
        .map_err(|err| err.to_string())?;
    let text = result
        .content
        .iter()
        .filter_map(|block| block.as_text().map(|text| text.text.clone()))
        .collect::<Vec<_>>()
        .join("\n");
    if result.is_error.unwrap_or(false) {
        return Err(if text.is_empty() {
            "tool failed".into()
        } else {
            text
        });
    }
    if text.is_empty() {
        Ok(json!({}).to_string())
    } else {
        Ok(text)
    }
}
