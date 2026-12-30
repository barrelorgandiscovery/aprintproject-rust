//! Compile-time extension loading for APrint.
//!
//! This crate is the only one that names extension crates. Loading is a Cargo
//! feature, not a search of the filesystem: no `dlopen`, no Wasm, and no jars.
//! Each extension is an optional dependency and its own feature. Every feature
//! that exists is listed in `default`, so a normal build links all of them and
//! `--no-default-features` leaves the registry empty.
//!
//! `pipeline` is on by default and registers the model-editor extension.
//! `--no-default-features` leaves the registry empty.

/// Compile-time extension loading. No dlopen, no wasm, no jars.
///
/// Each feature that exists is listed in `default`. The pipeline feature
/// registers [`aprint_pipeline::PipelineExtension`].
pub fn load_extensions(host: &mut aprint_host::Host) {
    #[cfg(feature = "pipeline")]
    host.register_extension(Box::new(aprint_pipeline::PipelineExtension));
    #[cfg(not(feature = "pipeline"))]
    let _ = host;
}

/// Starts the in-process MCP channel used by the studio assistant.
#[cfg(feature = "mcp")]
pub fn start_local_mcp(client: aprint_host::AgentClient) -> Result<aprint_mcp::LocalMcp, String> {
    aprint_mcp::LocalMcp::start(std::sync::Arc::new(client)).map_err(|err| err.to_string())
}

/// Starts the MCP listener. The studio drains the matching inbox on the UI thread.
#[cfg(feature = "mcp")]
pub fn start_mcp(
    client: aprint_host::AgentClient,
    port: u16,
) -> Result<aprint_mcp::McpServer, String> {
    aprint_mcp::McpServer::start_http(std::sync::Arc::new(client), port)
        .map_err(|err| err.to_string())
}

/// Serves MCP on standard input and output until the caller closes it.
#[cfg(feature = "mcp")]
pub fn serve_mcp_stdio(client: aprint_host::AgentClient) -> Result<(), String> {
    aprint_mcp::serve_stdio(std::sync::Arc::new(client)).map_err(|err| err.to_string())
}

#[cfg(feature = "mcp")]
pub use aprint_mcp::{LocalMcp, McpServer};

#[cfg(test)]
mod tests {
    use super::load_extensions;

    #[test]
    fn load_extensions_registers_the_pipeline() {
        let mut host = aprint_host::Host::new();
        load_extensions(&mut host);
        assert_eq!(host.extension_ids(), vec!["pipeline"]);
    }
}
