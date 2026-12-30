use std::sync::Arc;

use aprint_host::{catalog_json, AgentCall};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, Implementation, ProtocolVersion, ServerCapabilities, ServerConfig,
};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use rmcp::{tool, tool_handler, tool_router, ErrorData as McpError, ServerHandler};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::AgentBackend;

#[derive(Clone)]
pub struct AprintMcp {
    backend: Arc<dyn AgentBackend>,
    #[allow(dead_code)]
    tool_router: rmcp::handler::server::router::tool::ToolRouter<Self>,
}

#[derive(Debug, Deserialize, rmcp::schemars::JsonSchema)]
pub struct QueryArgs {
    /// session, desk, book, scale, holes, music, checks, library, instrument, capabilities, tuning, midi, midi_fit, model, jobs, catalog, or help
    pub target: String,
    #[serde(default)]
    pub book: Option<usize>,
    #[serde(default)]
    pub start_us: Option<i64>,
    /// Pipe-stop group, for holes
    #[serde(default)]
    pub group: Option<String>,
    /// True for only the selected holes, for holes
    #[serde(default)]
    pub selected: Option<bool>,
    #[serde(default)]
    pub end_us: Option<i64>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub topic: Option<String>,
    /// A MIDI file, or one .book file to read without opening it
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub instrument: Option<String>,
    /// .book files or folders, for checks
    #[serde(default)]
    pub files: Option<Vec<String>>,
    /// Number of an export job, for jobs
    #[serde(default)]
    pub job: Option<u64>,
}

#[derive(Debug, Deserialize, rmcp::schemars::JsonSchema)]
pub struct CommandArgs {
    /// Catalog id, for example `edit.merge` or `book.open`
    pub id: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Deserialize, rmcp::schemars::JsonSchema)]
pub struct ViewArgs {
    /// Named window. Default `studio`.
    #[serde(default)]
    pub window: Option<String>,
    #[serde(default)]
    pub include_image: Option<bool>,
    #[serde(default)]
    pub highlight: Option<String>,
    #[serde(default)]
    pub hole_ids: Option<Vec<u64>>,
    #[serde(default)]
    pub scroll_to_us: Option<i64>,
}

impl AprintMcp {
    pub fn new(backend: Arc<dyn AgentBackend>) -> Self {
        Self {
            backend,
            tool_router: Self::tool_router(),
        }
    }

    fn invoke(&self, call: AgentCall) -> Result<CallToolResult, McpError> {
        let reply = self.backend.call(call);
        if !reply.ok {
            let message = reply
                .error
                .unwrap_or_else(|| "agent call failed".to_string());
            return Err(McpError::invalid_params(message, None));
        }
        let mut content = vec![ContentBlock::text(reply.body.to_string())];
        if let Some(png) = reply.png {
            let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, png);
            content.push(ContentBlock::image(encoded, "image/png"));
        }
        Ok(CallToolResult::success(content))
    }
}

#[tool_router]
impl AprintMcp {
    /// Read the session, desk, book, holes, checks, library, catalog, or help.
    #[tool(
        description = "Read the studio. target is session, desk, book, scale, holes, music, checks, library, instrument, capabilities, tuning, midi, midi_fit, model, jobs, catalog, or help. scale lists tracks with midi and group. holes include midi, and selected true lists only the selected ones. desk has selected: the time, bars, tracks, and groups of the selection. music gives tempo, time signature, estimated key, and the chord of each bar, with the notes by group when start_us or end_us is set. tuning measures the recordings of an instrument in cents. midi and midi_fit need path or name. book, scale, holes, music, and checks also take path, one .book file, and leave the tabs alone; checks takes files, a list of .book files or folders. jobs follows the exports, with job for one of them. model reads the graph of the model editor. catalog and help accept name or topic; help topic lua gives the script rules."
    )]
    fn query(&self, Parameters(args): Parameters<QueryArgs>) -> Result<CallToolResult, McpError> {
        self.invoke(AgentCall::Query {
            target: args.target,
            args: json!({
                "book": args.book,
                "start_us": args.start_us,
                "group": args.group,
                "selected": args.selected,
                "end_us": args.end_us,
                "name": args.name,
                "topic": args.topic,
                "path": args.path,
                "instrument": args.instrument,
                "files": args.files,
                "job": args.job,
            }),
        })
    }

    /// Run one catalog command. Same ids as the menus.
    #[tool(
        description = "Run one catalog command id. book.new needs args.instrument. book.open needs args.path or args.name. midi.fit ranks transpositions. midi.import needs confirm after the person accepts. export.wav and export.ogg write a file, say whether they played the recordings or plain tones, and take args.files for several books; book.save_2010 takes args.files with args.folder. hole.add_many adds holes in one undo. script.run runs Lua on the open book: args.source or args.name, args.parameters, args.dry_run. chord.voice puts args.chords, such as Dm7 and G7, on playable tracks and writes nothing. play.preview plays args.chords or args.holes without writing them. model.build opens a graph from args.boxes and args.links, model.run runs it. Other examples: edit.merge, instrument.select, play.start."
    )]
    fn command(
        &self,
        Parameters(args): Parameters<CommandArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.invoke(AgentCall::Command {
            id: args.id,
            args: args.args,
        })
    }

    /// See the desk, optionally with a PNG of a named window.
    #[tool(
        description = "Show the desk. Set include_image to receive a PNG of the named window. highlight names a control or hole."
    )]
    fn view(&self, Parameters(args): Parameters<ViewArgs>) -> Result<CallToolResult, McpError> {
        self.invoke(AgentCall::View {
            args: json!({
                "window": args.window,
                "include_image": args.include_image.unwrap_or(false),
                "highlight": args.highlight,
                "hole_ids": args.hole_ids,
                "scroll_to_us": args.scroll_to_us,
            }),
        })
    }
}

#[tool_handler]
impl ServerHandler for AprintMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_prompts()
                .build(),
        )
        .with_server_info(Implementation::from_build_env())
        .with_protocol_version(ProtocolVersion::V_2024_11_05)
        .with_instructions(
            "APrint Studio agent. Read aprint://desk, then query, then command. Use view to show the person a window or a highlight. Tools: query, command, view. query help with topic book.new, library, midi.fit, or export.wav. If library.instruments is empty, query library opens data/repository relative to the current directory. A dirty close, an overwrite, or midi.import returns needs_confirm unless confirm is true. Propose the best MIDI transposition before importing."
                .to_string(),
        )
    }

    async fn list_resources(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListResourcesResult, McpError> {
        let resources = [
            ("aprint://session", "session"),
            ("aprint://desk", "desk"),
            ("aprint://library", "library"),
            ("aprint://commands", "commands"),
            ("aprint://docs/help", "help"),
        ]
        .into_iter()
        .map(|(uri, name)| rmcp::model::Resource::new(uri, name.to_string()))
        .collect();
        Ok(rmcp::model::ListResourcesResult {
            resources,
            ..Default::default()
        })
    }

    async fn read_resource(
        &self,
        request: rmcp::model::ReadResourceRequestParams,
        _: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ReadResourceResponse, McpError> {
        let uri = request.uri.to_string();
        if uri == "aprint://commands" {
            return Ok(rmcp::model::ReadResourceResult::new(vec![
                rmcp::model::ResourceContents::text(catalog_json().to_string(), uri),
            ])
            .into());
        }
        let reply = self.backend.call(AgentCall::Resource { uri: uri.clone() });
        if !reply.ok {
            return Err(McpError::resource_not_found(
                reply.error.unwrap_or_else(|| "resource_not_found".into()),
                Some(json!({ "uri": uri })),
            ));
        }
        Ok(
            rmcp::model::ReadResourceResult::new(vec![rmcp::model::ResourceContents::text(
                reply.body.to_string(),
                uri,
            )])
            .into(),
        )
    }

    async fn list_prompts(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListPromptsResult, McpError> {
        Ok(rmcp::model::ListPromptsResult {
            prompts: vec![
                prompt(
                    "explain-desk",
                    "Describe the open windows and the next step",
                ),
                prompt("check-book", "Run the checkers and jump to the first issue"),
                prompt(
                    "import-midi",
                    "Walk MIDI import, missing notes, and the new book",
                ),
                prompt("edit-selection", "Work on the current selection with undo"),
                prompt("create-book", "Create a new book for a named instrument"),
                prompt(
                    "open-library",
                    "Open the instrument repository and list instruments",
                ),
                prompt(
                    "import-midi-fit",
                    "Scan a MIDI file, rank transpositions, and propose the best shift",
                ),
                prompt(
                    "export-book",
                    "Export the open book and name the written path",
                ),
                prompt(
                    "arrange-under-scale",
                    "Propose playable arrangements under the scale constraints",
                ),
            ],
            ..Default::default()
        })
    }

    async fn get_prompt(
        &self,
        request: rmcp::model::GetPromptRequestParams,
        _: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::GetPromptResponse, McpError> {
        let text = match request.name.as_str() {
            "explain-desk" => {
                "Read aprint://desk. Tell the person which window is focused, which tool is active, and what they can do next. Do not invent hole data."
            }
            "check-book" => {
                "Call query with target checks. If there is an issue, command view.scroll to that hole, then explain the constraint in millimetres."
            }
            "import-midi" | "import-midi-fit" => {
                "Ask which file and instrument if they are missing. command midi.scan, then midi.fit. Show notes, range, coverage, ranked transpositions, and unmatched pitches. Propose the best transposition so the person can import and then work the book. Do not import until they accept. Then midi.import with confirm true."
            }
            "export-book" => {
                "Ask the format if it is missing: wav, ogg, midi, pdf, or movie. command the matching export id. Show title, instrument, format, and path. If needs_confirm, ask before confirm true."
            }
            "arrange-under-scale" => {
                "query music for the key and the chord of each bar. command chord.voice to place chords on existing tracks. Offer play.preview so the person can hear an option. Ask which option to keep. After the person chooses, hole.add_many once with the holes chord.voice returned. Remind that undo restores the book."
            }
            "edit-selection" => {
                "Read selected from the desk: the passage or the tracks the person dragged, with the bars and the groups. query holes with selected true gives the notes. Propose one edit, run it with command, and remind the person that undo restores the book."
            }
            "create-book" => {
                "query library. If instruments is empty, the studio opens data/repository. command book.new with args.instrument set to the matching library name. Then query book and reply with the title and instrument."
            }
            "open-library" => {
                "query library. If instruments is empty, command library.open with no path, or with data/repository relative to the current directory. Then list instruments[].name."
            }
            other => {
                return Err(McpError::invalid_params(
                    format!("unknown prompt {other}"),
                    None,
                ))
            }
        };
        Ok(
            rmcp::model::GetPromptResult::new(vec![rmcp::model::PromptMessage::new_text(
                rmcp::model::Role::User,
                text,
            )])
            .into(),
        )
    }
}

fn prompt(name: &str, description: &str) -> rmcp::model::Prompt {
    rmcp::model::Prompt::new(name, Some(description.to_string()), None)
}

pub async fn serve_http(
    backend: Arc<dyn AgentBackend>,
    port: u16,
    shutdown: tokio_util::sync::CancellationToken,
    ready: std::sync::mpsc::Sender<anyhow::Result<std::net::SocketAddr>>,
) -> anyhow::Result<()> {
    let service = StreamableHttpService::new(
        {
            let backend = backend.clone();
            move || Ok(AprintMcp::new(backend.clone()))
        },
        LocalSessionManager::default().into(),
        StreamableHttpServerConfig::default()
            .with_cancellation_token(shutdown.child_token())
            .with_json_response(true)
            .with_legacy_session_mode(false),
    );
    let router = axum::Router::new().route_service("/mcp", service);
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(err) => {
            let _ = ready.send(Err(anyhow::anyhow!("port {port}: {err}")));
            return Ok(());
        }
    };
    let addr = listener.local_addr()?;
    let _ = ready.send(Ok(addr));
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            shutdown.cancelled().await;
        })
        .await?;
    Ok(())
}
