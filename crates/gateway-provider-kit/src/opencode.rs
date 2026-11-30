//! Declarative OpenCode Console (pay-as-you-go), OpenCode Go (subscription) and the
//! anonymous public free tier specs.
//!
//! Metered and Go lanes use real API keys. The `opencode-free-api` lane is the
//! anonymous public tier: it authenticates with `Bearer public`, so the gateway
//! rewrites these requests into the official CLI shape (see
//! `protocol::opencode::free_tier`) instead of synthesizing a fake paid identity.

use crate::descriptor::{
    EndpointSurface, ProviderAuthKind, ProviderDescriptor, ProviderUiFieldSpec,
};

pub const LINE_OPENCODE_OFFICIAL_API: &str = "line-opencode-official-api";

pub const OPENCODE_METERED_PRESET: &str = "opencode-api";
pub const OPENCODE_GO_PRESET: &str = "opencode-go-api";
/// 免费层预设：无需 API key，匿名 `Bearer public`。
pub const OPENCODE_FREE_PRESET: &str = "opencode-free-api";

/// 免费层鉴权模式标识，存于 provider account 的 `auth_mode`。
pub const OPENCODE_FREE_AUTH_MODE: &str = "opencode_public";
/// 免费层匿名令牌字面量。
pub const OPENCODE_PUBLIC_TOKEN: &str = "public";

/// 免费层只接受空 key 或 `public`；任何真实 key 都不应落到匿名通道。
pub fn valid_opencode_public_token(token: &str) -> bool {
    let token = token.trim();
    token.is_empty() || token.eq_ignore_ascii_case(OPENCODE_PUBLIC_TOKEN)
}

pub const OPENCODE_METERED_BASE_URL: &str = "https://opencode.ai/inference/openai/v1";
pub const OPENCODE_GO_BASE_URL: &str = "https://opencode.ai/inference/go/openai/v1";

pub const OPENCODE_METERED_MESSAGES_URL: &str =
    "https://opencode.ai/inference/anthropic/v1/messages";
pub const OPENCODE_GO_MESSAGES_URL: &str = "https://opencode.ai/inference/go/anthropic/v1/messages";

pub const OPENCODE_METERED_MODELS_URL: &str = "https://opencode.ai/inference/v1/models";
pub const OPENCODE_GO_MODELS_URL: &str = "https://opencode.ai/inference/go/v1/models";
pub const OPENCODE_GO_USAGE_URL: &str = "https://opencode.ai/inference/go/v1/usage";

const ENDPOINTS: &[EndpointSurface] = &[
    EndpointSurface::ChatCompletions,
    EndpointSurface::Responses,
    EndpointSurface::AnthropicMessages,
    EndpointSurface::Embeddings,
];

const UI_FIELDS: &[ProviderUiFieldSpec] = &[ProviderUiFieldSpec {
    key: "apiKey",
    label_zh: "OpenCode Console API Key",
    label_en: "OpenCode Console API Key",
    secret: true,
    required: true,
    placeholder: "oc_sk_...",
}];

pub const OPENCODE_CONSOLE_DESCRIPTOR: ProviderDescriptor = ProviderDescriptor {
    line_feature: LINE_OPENCODE_OFFICIAL_API,
    preset_id: OPENCODE_METERED_PRESET,
    vendor_key: "opencode",
    vendor_name: "OpenCode",
    default_base_url: OPENCODE_METERED_BASE_URL,
    allowed_base_urls: &[OPENCODE_METERED_BASE_URL],
    models_catalog_path: None,
    auth_kind: ProviderAuthKind::BearerApiKey,
    endpoints: ENDPOINTS,
    ui_fields: UI_FIELDS,
};

pub const OPENCODE_GO_DESCRIPTOR: ProviderDescriptor = ProviderDescriptor {
    line_feature: LINE_OPENCODE_OFFICIAL_API,
    preset_id: OPENCODE_GO_PRESET,
    vendor_key: "opencode",
    vendor_name: "OpenCode Go",
    default_base_url: OPENCODE_GO_BASE_URL,
    allowed_base_urls: &[OPENCODE_GO_BASE_URL],
    models_catalog_path: None,
    auth_kind: ProviderAuthKind::BearerApiKey,
    endpoints: ENDPOINTS,
    ui_fields: UI_FIELDS,
};

/// 免费层走与 Console 相同的 `/inference` 表面，但不携带任何真实凭据。
pub const OPENCODE_FREE_DESCRIPTOR: ProviderDescriptor = ProviderDescriptor {
    line_feature: LINE_OPENCODE_OFFICIAL_API,
    preset_id: OPENCODE_FREE_PRESET,
    vendor_key: "opencode",
    vendor_name: "OpenCode Free (public)",
    default_base_url: OPENCODE_METERED_BASE_URL,
    allowed_base_urls: &[OPENCODE_METERED_BASE_URL],
    models_catalog_path: None,
    auth_kind: ProviderAuthKind::Anonymous,
    endpoints: ENDPOINTS,
    ui_fields: &[],
};

pub const OPENCODE_DESCRIPTORS: &[ProviderDescriptor] = &[
    OPENCODE_CONSOLE_DESCRIPTOR,
    OPENCODE_GO_DESCRIPTOR,
    OPENCODE_FREE_DESCRIPTOR,
];

/// Validates personal (`oc_sk_...`) and legacy Zen (`sk-...`) API keys while rejecting
/// anonymous `public` tokens, ellipsis placeholders, whitespace, and control bytes.
pub fn valid_opencode_api_key(key: &str) -> bool {
    if key.len() < 6 || key.len() > 16_384 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return false;
    }
    if key.eq_ignore_ascii_case("public")
        || key.eq_ignore_ascii_case("sk-your-zen-key")
        || key.ends_with("...")
    {
        return false;
    }
    key.strip_prefix("oc_sk_")
        .or_else(|| key.strip_prefix("sk-"))
        .is_some_and(|rest| !rest.is_empty())
}
