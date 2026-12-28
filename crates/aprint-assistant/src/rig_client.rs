//! Native chat providers through Rig completions.

use rig_core::completion::message::{
    AssistantContent, AssistantMessage, CallId, Message, ToolName,
};
use rig_core::completion::{CompletionRequest, ToolDefinition};
use rig_core::driver::DynModel;
use rig_core::operation::Completion;
use rig_core::providers::anthropic::AnthropicConfig;
use rig_core::providers::gemini::GeminiConfig;
use rig_core::providers::ollama::OllamaConfig;
use rig_core::providers::openai::wire::{MISTRAL, OPENAI};
use rig_core::providers::openai::OpenAIConfig;
use serde_json::{json, Value};

use crate::client::{
    trim_slash, ChatMessage, ClientConfig, ClientError, ModelTurn, ToolCall, ToolSpec,
};
use crate::provider::Provider;

/// One Rig completion for a native chat provider.
pub fn complete(
    config: &ClientConfig,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<ModelTurn, ClientError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| ClientError::Message(err.to_string()))?;
    runtime.block_on(complete_async(config, messages, tools))
}

async fn complete_async(
    config: &ClientConfig,
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<ModelTurn, ClientError> {
    let model = dyn_model(config)?;
    let request = completion_request(messages, tools)?;
    let Some(effort) = reasoning_effort(config.provider) else {
        return call(&model, request).await;
    };
    let short = request
        .clone()
        .additional_params(json!({ "reasoning_effort": effort }));
    match call(&model, short).await {
        // A model without this setting refuses the whole request.
        Err(err) if err.to_string().to_lowercase().contains("reasoning") => {
            call(&model, request).await
        }
        answer => answer,
    }
}

async fn call(
    model: &DynModel<Completion>,
    request: CompletionRequest,
) -> Result<ModelTurn, ClientError> {
    let response = model
        .call(request)
        .await
        .map_err(|err| ClientError::Message(err.to_string()))?;
    Ok(model_turn(&response))
}

/// A turn is many short rounds, and without this Grok thinks for up to a minute
/// before each one. The other providers keep their own setting.
fn reasoning_effort(provider: Provider) -> Option<&'static str> {
    (provider == Provider::Cursor).then_some("low")
}

fn dyn_model(config: &ClientConfig) -> Result<DynModel<Completion>, ClientError> {
    let model = config.model.trim();
    let key = config.api_key.trim();
    let base = trim_slash(&config.base_url);
    let erased: DynModel<Completion> = match config.provider {
        Provider::OpenAi => {
            let mut openai = OpenAIConfig::with_key(&OPENAI, key);
            if !base.is_empty() {
                openai = openai.with_base_url(base);
            }
            openai.client().chat(model).into()
        }
        Provider::Mistral => {
            let mut mistral = OpenAIConfig::with_key(&MISTRAL, key);
            if !base.is_empty() {
                mistral = mistral.with_base_url(strip_suffix(&base, "/v1"));
            }
            mistral.client().chat(model).into()
        }
        Provider::Ollama => {
            let mut ollama = OllamaConfig::new();
            if !base.is_empty() {
                ollama = ollama.with_base_url(strip_suffix(&base, "/v1"));
            }
            if !key.is_empty() {
                ollama = ollama.with_api_key(key);
            }
            ollama.client().completion(model).into()
        }
        Provider::OpenAiCompat | Provider::Cursor => {
            if base.is_empty() {
                return Err(ClientError::Message("base URL is empty".into()));
            }
            OpenAIConfig::new(key)
                .with_base_url(base)
                .client()
                .chat(model)
                .into()
        }
        Provider::Anthropic => {
            let mut anthropic = AnthropicConfig::new(key);
            if !base.is_empty() {
                anthropic = anthropic.with_base_url(base);
            }
            anthropic.client().completion(model).into()
        }
        Provider::Gemini => {
            let mut gemini = GeminiConfig::new(key);
            if !base.is_empty() {
                gemini = gemini.with_base_url(strip_suffix(&base, "/v1beta"));
            }
            gemini.client().completion(model).into()
        }
        Provider::Off => {
            return Err(ClientError::Message("assistant is off".into()));
        }
    };
    Ok(erased)
}

fn completion_request(
    messages: &[ChatMessage],
    tools: &[ToolSpec],
) -> Result<CompletionRequest, ClientError> {
    let (preamble, mut history) = rig_messages(messages)?;
    let prompt = history
        .pop()
        .ok_or_else(|| ClientError::Message("empty conversation".into()))?;
    let mut request = CompletionRequest::new(prompt).messages(history);
    if !preamble.is_empty() {
        request = request.preamble(preamble);
    }
    if !tools.is_empty() {
        let defs = tools
            .iter()
            .map(tool_definition)
            .collect::<Result<Vec<_>, _>>()?;
        request = request.tools(defs);
    }
    Ok(request)
}

fn rig_messages(messages: &[ChatMessage]) -> Result<(String, Vec<Message>), ClientError> {
    let mut preamble = String::new();
    let mut history = Vec::new();
    for message in messages {
        match message {
            ChatMessage::System(text) => {
                if !preamble.is_empty() {
                    preamble.push('\n');
                }
                preamble.push_str(text);
            }
            ChatMessage::User(text) => history.push(Message::user(text.clone())),
            ChatMessage::Assistant { text, tool_calls } => {
                history.push(assistant_message(text, tool_calls)?);
            }
            ChatMessage::Tool { id, name, content } => {
                let tool = ToolName::new(name.clone())
                    .map_err(|err| ClientError::Message(err.to_string()))?;
                history.push(Message::tool_result(
                    CallId::from_wire(id.clone()),
                    tool,
                    content.clone(),
                ));
            }
        }
    }
    Ok((preamble, history))
}

fn assistant_message(text: &str, tool_calls: &[ToolCall]) -> Result<Message, ClientError> {
    if tool_calls.is_empty() {
        return Ok(Message::assistant(text.to_string()));
    }
    let mut content = Vec::new();
    if !text.trim().is_empty() {
        content.push(AssistantContent::text(text.to_string()));
    }
    for call in tool_calls {
        let name = ToolName::new(call.name.clone())
            .map_err(|err| ClientError::Message(err.to_string()))?;
        content.push(AssistantContent::tool_call(
            call.id.clone(),
            name,
            call.arguments.clone(),
        ));
    }
    Ok(Message::Assistant(AssistantMessage::new(content)))
}

fn tool_definition(tool: &ToolSpec) -> Result<ToolDefinition, ClientError> {
    let name = ToolName::new(tool.name).map_err(|err| ClientError::Message(err.to_string()))?;
    Ok(ToolDefinition::new(
        name,
        tool.description,
        tool.parameters.clone(),
    ))
}

fn model_turn(response: &rig_core::completion::CompletionResponse) -> ModelTurn {
    let tool_calls = response
        .tool_calls()
        .map(|call| ToolCall {
            id: call.id.wire().into_owned(),
            name: call.function.name.as_str().to_string(),
            arguments: Value::Object(call.function.arguments.clone()),
        })
        .collect();
    ModelTurn {
        text: response.text(),
        tool_calls,
    }
}

fn strip_suffix(url: &str, suffix: &str) -> String {
    url.strip_suffix(suffix).unwrap_or(url).to_string()
}

#[cfg(test)]
mod tests {
    use super::{completion_request, rig_messages};
    use crate::client::{ChatMessage, ToolCall, ToolSpec};
    use serde_json::json;

    #[test]
    fn system_text_becomes_the_preamble() {
        let (preamble, history) = rig_messages(&[
            ChatMessage::System("Stay brief.".into()),
            ChatMessage::User("Hello".into()),
        ])
        .expect("messages");
        assert_eq!(preamble, "Stay brief.");
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn tool_round_trip_stays_in_history() {
        let request = completion_request(
            &[
                ChatMessage::User("Open the book".into()),
                ChatMessage::Assistant {
                    text: String::new(),
                    tool_calls: vec![ToolCall {
                        id: "c1".into(),
                        name: "command".into(),
                        arguments: json!({ "id": "book.open" }),
                    }],
                },
                ChatMessage::Tool {
                    id: "c1".into(),
                    name: "command".into(),
                    content: "{\"ok\":true}".into(),
                },
            ],
            &[ToolSpec {
                name: "command",
                description: "Run a command",
                parameters: json!({ "type": "object" }),
            }],
        )
        .expect("request");
        assert_eq!(request.chat_history.len(), 3);
        assert_eq!(request.tools.len(), 1);
    }
}
