use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

#[path = "canonical_audio.rs"]
pub mod audio;
pub use audio::{RawAudioUpload, RawAudioUploadScopeGuard};

/// Protocol family of the incoming request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProtocolFamily {
    #[serde(rename = "open_ai")]
    OpenAi,
    #[serde(rename = "open_ai_realtime")]
    OpenAiRealtime,
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "gemini_generate_content")]
    GeminiGenerateContent,
    #[serde(rename = "gemini_live")]
    GeminiLive,
    #[serde(rename = "bedrock_converse")]
    BedrockConverse,
    #[serde(rename = "cohere_chat", alias = "cohere_chat_v2")]
    CohereChat,
    #[serde(rename = "dashscope_text")]
    DashScope,
    #[serde(rename = "dashscope_multimodal")]
    DashScopeMultimodal,
    #[serde(rename = "search", alias = "search_api", alias = "linkup")]
    SearchApi,
    #[serde(rename = "systemone")]
    SystemOne,
}

/// Which API endpoint was called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointKind {
    ChatCompletions,
    Completions,
    Embeddings,
    ImagesGenerations,
    ImagesEdits,
    MusicGenerations,
    VideosGenerations,
    AudioTranscriptions,
    AudioSpeech,
    Messages,
    Responses,
    Search,
    Fetch,
    ResearchCreate,
    ResearchList,
    ResearchGet,
    CreditsBalance,
    #[serde(rename = "systemone")]
    SystemOne,
}

/// Role in a conversation turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

/// A single content part within a message.
///
/// The `#[serde(tag = "type")]` discriminant matches the wire format used by
/// both OpenAI and Anthropic APIs, and mirrors the legacy TypeScript
/// `CanonicalContentPart` union type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentPart {
    Text {
        text: String,
    },
    ImageUrl {
        image_url: String,
        detail: Option<String>,
    },
    Json {
        value: Value,
    },
    Raw {
        value: Value,
    },
}

impl ContentPart {
    /// Return the text payload if this part is a [`ContentPart::Text`] variant,
    /// otherwise return `None`.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            ContentPart::Text { text } => Some(text.as_str()),
            ContentPart::Raw { value } => value
                .get("type")
                .and_then(|kind| kind.as_str())
                .filter(|kind| *kind == "text")
                .and_then(|_| value.get("text"))
                .and_then(|text| text.as_str()),
            _ => None,
        }
    }
}

/// A tool call emitted by the assistant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanonicalToolCall {
    pub id: Option<String>,
    /// The call type (e.g. `"function"`).
    #[serde(rename = "type")]
    pub call_type: String,
    pub name: Option<String>,
    /// JSON-encoded argument string, matching the OpenAI wire format.
    pub arguments: Option<String>,
    /// Original vendor-specific fields, preserved verbatim.
    pub raw: HashMap<String, Value>,
}

/// A single message in the conversation history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanonicalMessage {
    pub role: MessageRole,
    pub content: Vec<ContentPart>,
    pub name: Option<String>,
    pub tool_call_id: Option<String>,
    pub tool_calls: Vec<CanonicalToolCall>,
}

impl CanonicalMessage {
    /// Join all [`ContentPart::Text`] parts into a single string separated by
    /// newlines.  Non-text parts are silently skipped.
    pub fn text_content(&self) -> String {
        self.content
            .iter()
            .filter_map(|p| p.as_text())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A tool definition provided by the caller.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanonicalTool {
    /// Tool type string (e.g. `"function"`).
    #[serde(rename = "type")]
    pub tool_type: String,
    pub name: Option<String>,
    pub description: Option<String>,
    /// JSON Schema object describing the tool's input parameters.
    pub input_schema: Option<Value>,
    /// Original vendor-specific fields, preserved verbatim.
    pub raw: HashMap<String, Value>,
}

/// Token counts reported by the upstream provider.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub cache_creation_input_tokens: Option<u64>,
    pub cache_read_input_tokens: Option<u64>,
}

/// The canonical, vendor-neutral relay request.
///
/// This is the intermediate representation that all protocol adapters
/// (OpenAI, Anthropic) normalise into before the request enters the
/// routing/filtering pipeline. It mirrors the legacy TypeScript
/// `CanonicalRelayRequest` shape and
/// adds the `extra` escape hatch from the Rust NeuroLoom codebase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalRelayRequest {
    /// Which protocol family the request originated from.
    pub protocol_family: ProtocolFamily,
    /// The specific endpoint that was called.
    pub endpoint_kind: EndpointKind,
    /// The model identifier requested by the caller, if any.
    pub requested_model: Option<String>,
    /// Whether the caller wants a streaming response.
    pub stream: bool,
    /// The full conversation history in canonical form.
    pub messages: Vec<CanonicalMessage>,
    /// Tool definitions available to the model.
    pub tools: Vec<CanonicalTool>,
    /// Tool-choice directive (vendor-specific JSON structure, preserved as-is).
    pub tool_choice: Option<Value>,
    /// Reasoning / thinking configuration blob (vendor-specific).
    pub reasoning: Option<Value>,
    /// Caller-supplied metadata key-value pairs.
    pub metadata: Option<HashMap<String, Value>>,
    /// The raw, unparsed request body — kept so adapters can re-pack it for
    /// the upstream without round-trip loss.
    pub raw_body: Value,
    /// Responses API: the ID of the response this continues.
    pub previous_response_id: Option<String>,
    /// Explicit session key extracted from caller-supplied session/user fields.
    pub explicit_session_key: Option<String>,
    /// Vendor-specific parameter escape hatch.
    ///
    /// Key-value pairs here are merged into the packed upstream request body,
    /// allowing callers to pass provider-specific parameters without changing
    /// the canonical type.
    #[serde(default)]
    pub extra: HashMap<String, Value>,
}

impl CanonicalRelayRequest {
    /// Concatenate all text content from all messages, separated by newlines.
    ///
    /// Useful as a quick plaintext view for content-filtering purposes.
    pub fn messages_text(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        for msg in &self.messages {
            for part in &msg.content {
                if let Some(text) = part.as_text() {
                    parts.push(text);
                }
            }
        }
        parts.join("\n")
    }

    /// Compute the UTF-8 byte length that `messages_text()` would produce (ignoring
    /// whitespace-only emptiness checks accurately) with zero heap allocations.
    pub fn messages_non_whitespace_byte_len(&self) -> usize {
        let mut total_bytes = 0usize;
        let mut non_empty_parts = 0usize;
        let mut has_non_whitespace = false;
        for msg in &self.messages {
            for part in &msg.content {
                if let Some(text) = part.as_text() {
                    total_bytes = total_bytes.saturating_add(text.len());
                    non_empty_parts += 1;
                    if !has_non_whitespace && !text.trim().is_empty() {
                        has_non_whitespace = true;
                    }
                }
            }
        }
        if !has_non_whitespace {
            return 0;
        }
        total_bytes.saturating_add(non_empty_parts.saturating_sub(1))
    }

    /// Return the text of the first system message, if one exists.
    pub fn system_message(&self) -> Option<&str> {
        self.messages
            .iter()
            .find(|m| m.role == MessageRole::System)
            .and_then(|m| m.content.first())
            .and_then(|p| p.as_text())
    }

    /// Return the scoped zero-copy audio upload carrier if registered for this request.
    pub fn raw_audio_upload(&self) -> Option<Arc<RawAudioUpload>> {
        audio::raw_audio_upload_from_body(&self.raw_body)
    }
}

/// The canonical response produced after relaying to an upstream provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalRelayResponse {
    /// Ordered native Bedrock response state; never a cross-provider reasoning alias.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bedrock_turn: Option<super::bedrock_turn::BedrockAssistantTurn>,
    /// Ordered Google state is source-scoped; flat text/tools remain its compatibility projection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertex_turn: Option<super::vertex_turn::VertexAssistantTurn>,
    /// Present only when a parser observed the original provider declaration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_declaration: Option<super::model_declaration::ModelDeclaration>,
    /// The model name reported by the upstream provider.
    pub model: String,
    /// Assembled text content of the response.
    pub text: String,
    /// Final answer-level sources; no text offsets or verification are implied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<super::response_sources::ResponseSource>,
    /// Token usage figures, if reported by the upstream.
    pub usage: Option<TokenUsage>,
    /// Any tool calls the model requested.
    pub tool_calls: Vec<CanonicalToolCall>,
    /// The HTTP status code returned by the upstream provider.
    pub upstream_status: Option<u16>,
    /// The finish/stop reason string (e.g. `"stop"`, `"tool_calls"`).
    pub finish_reason: Option<String>,
}

/// A single chunk in a streaming response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamChunk {
    /// Incremental text delta for this chunk.
    pub delta_text: Option<String>,
    /// Incremental tool-call delta for this chunk.
    pub delta_tool_call: Option<CanonicalToolCall>,
    /// Model name (usually only present in the first chunk).
    pub model: Option<String>,
    /// Usage figures (usually only present in the final chunk).
    pub usage: Option<TokenUsage>,
    /// Finish reason (only set on the terminal chunk).
    pub finish_reason: Option<String>,
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
#[path = "canonical_tests.rs"]
mod tests;
