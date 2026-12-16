use super::*;

// ── needs_tool_injection ────────────────────────────────────────────

#[test]
fn native_openai_models_no_injection() {
    assert!(!needs_tool_injection("gpt-4o", "openai_compatible"));
    assert!(!needs_tool_injection("gpt-3.5-turbo", "openai_compatible"));
    assert!(!needs_tool_injection("GPT-4o", "openai_compatible"));
}

#[test]
fn native_reasoning_models_no_injection() {
    assert!(!needs_tool_injection("o1-preview", "openai_compatible"));
    assert!(!needs_tool_injection("o3-mini", "openai_compatible"));
    assert!(!needs_tool_injection("o4-mini", "openai_compatible"));
    assert!(!needs_tool_injection("o1", "openai_compatible"));
    assert!(!needs_tool_injection("o3", "openai_compatible"));
}

#[test]
fn native_claude_models_no_injection() {
    assert!(!needs_tool_injection(
        "claude-3-5-sonnet",
        "openai_compatible"
    ));
    assert!(!needs_tool_injection(
        "claude-sonnet-4-6",
        "openai_compatible"
    ));
}

#[test]
fn anthropic_adapter_no_injection() {
    assert!(!needs_tool_injection("any-model", "anthropic_compatible"));
    assert!(!needs_tool_injection(
        "deepseek-chat",
        "anthropic_compatible"
    ));
}

#[test]
fn gemini_and_native_protocol_adapters_never_inject() {
    assert!(!needs_tool_injection(
        "google-gemini-api-fixture",
        "gemini_api_compatible"
    ));
    assert!(!needs_tool_injection(
        "google-gemini-api-fixture",
        "gemini_api_modular_compatible"
    ));
    assert!(!needs_tool_injection(
        "aistudio-web-reverse-fixture",
        "aistudio_web_reverse_compatible"
    ));
    assert!(!needs_tool_injection(
        "gemini-2.5-flash",
        "gemini_canvas_compatible"
    ));
    assert!(!needs_tool_injection(
        "gemini-2.5-flash",
        "gemini_canvas_web_reverse_compatible"
    ));
    assert!(!needs_tool_injection("command-r-plus", "cohere_compatible"));
    assert!(!needs_tool_injection(
        "claude-bedrock",
        "bedrock_converse_compatible"
    ));
}

#[test]
fn deepseek_needs_injection() {
    assert!(needs_tool_injection("deepseek-chat", "openai_compatible"));
    assert!(needs_tool_injection("deepseek-coder", "openai_compatible"));
    assert!(needs_tool_injection("DeepSeek-V2", "openai_compatible"));
}

#[test]
fn unknown_model_needs_injection() {
    assert!(needs_tool_injection("my-custom-model", "openai_compatible"));
    assert!(needs_tool_injection("llama-3-70b", "openai_compatible"));
    assert!(needs_tool_injection("qwen-72b", "openai_compatible"));
    assert!(needs_tool_injection(
        "deepseek/deepseek-chat",
        "openai_compatible"
    ));
    assert!(needs_tool_injection(
        "meta-llama/llama-3-70b",
        "openai_compatible"
    ));
}

#[test]
fn namespaced_and_modern_qwen_or_gemini_models_keep_native_tools() {
    for model in [
        "openai/gpt-4o",
        "openai/o3-mini",
        "anthropic/claude-sonnet-4-6",
        "gemini-2.5-flash",
        "google/gemini-2.5-flash",
        "OpenUncensored/Qwen4-35B-A3B-Uncensored",
        "Qwen/Qwen3-235B-A22B",
        "Qwen3.5-32B",
        "alibaba/qwen-3-30b",
        " registry/Team/ QwEn-4.1-32B  ",
        "QWEN3:8b",
        "qwen4_instruct",
        "vendor/qwen-3",
        " team/a/GeMiNi-2.5-flash ",
        "a/b/O4",
    ] {
        assert!(!needs_tool_injection(model, "openai_compatible"), "{model}");
    }
}

#[test]
fn namespace_and_similar_version_numbers_do_not_grant_native_tools() {
    for model in [
        "Qwen/Qwen2.5-72B",
        "qwen-2.5",
        "qwen30-7b",
        "qwen-40-7b",
        "qwen3rd-party",
        "gpt-team/custom",
        "gpt-team/",
        "org/  ",
        "",
    ] {
        assert!(needs_tool_injection(model, "openai_compatible"), "{model}");
    }
    assert!(needs_tool_injection(
        "org/qwen3",
        "chatgpt_web_reverse_compatible"
    ));
}
