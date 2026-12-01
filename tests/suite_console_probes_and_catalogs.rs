//! Consolidated integration contract suite (console_probes_and_catalogs) to reduce redundant binary linking.
#[cfg(feature = "line-accio-web-reverse-api")]
#[path = "consolidated_suites/console_probes_and_catalogs/console_accio_model_probe_contract.rs"]
mod console_accio_model_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_anthropic_catalog_contract.rs"]
mod console_anthropic_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_anthropic_probe_contract.rs"]
mod console_anthropic_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_antigravity_oauth_contract.rs"]
mod console_antigravity_oauth_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_bedrock_model_probe_contract.rs"]
mod console_bedrock_model_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_chatgpt_web_catalog_contract.rs"]
mod console_chatgpt_web_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_chatgpt_web_probe_contract.rs"]
mod console_chatgpt_web_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_codex_model_probe_contract.rs"]
mod console_codex_model_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_cohere_catalog_contract.rs"]
mod console_cohere_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_cohere_probe_contract.rs"]
mod console_cohere_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_credential_probe_contract.rs"]
mod console_credential_probe_contract;
#[cfg(feature = "line-dim-user-oauth")]
#[path = "consolidated_suites/console_probes_and_catalogs/console_dim_catalog_contract.rs"]
mod console_dim_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_dim_oauth_management_contract.rs"]
mod console_dim_oauth_management_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_exa_search_probe_contract.rs"]
mod console_exa_search_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_flowmusic_import_contract.rs"]
mod console_flowmusic_import_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_gemini_catalog_contract.rs"]
mod console_gemini_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_gemini_probe_contract.rs"]
mod console_gemini_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_gemini_web_probe_contract.rs"]
mod console_gemini_web_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_grok_oauth_contract.rs"]
mod console_grok_oauth_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_groq_catalog_contract.rs"]
mod console_groq_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_jina_probe_contract.rs"]
mod console_jina_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_linkup_search_probe_contract.rs"]
mod console_linkup_search_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_luma_mcp_catalog_contract.rs"]
mod console_luma_mcp_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_luma_models_contract.rs"]
mod console_luma_models_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_luma_oauth_management_contract.rs"]
mod console_luma_oauth_management_contract;
#[cfg(all(
    feature = "line-river-official-api",
    feature = "line-cloudflare-workers-ai"
))]
#[path = "consolidated_suites/console_probes_and_catalogs/console_magpie_api_catalog_contract.rs"]
mod console_magpie_api_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_manual_pool_probe_contract.rs"]
mod console_manual_pool_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_nvidia_catalog_contract.rs"]
mod console_nvidia_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_nvidia_model_probe_contract.rs"]
mod console_nvidia_model_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_openai_catalog_contract.rs"]
mod console_openai_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_openrouter_catalog_contract.rs"]
mod console_openrouter_catalog_contract;
#[cfg(feature = "line-perplexity-search-official-vendor-api")]
#[path = "consolidated_suites/console_probes_and_catalogs/console_perplexity_search_probe_contract.rs"]
mod console_perplexity_search_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_poe_catalog_contract.rs"]
mod console_poe_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_qwen_catalog_contract.rs"]
mod console_qwen_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_tavily_search_probe_contract.rs"]
mod console_tavily_search_probe_contract;
#[cfg(feature = "line-together-openai-aggregator-api")]
#[path = "consolidated_suites/console_probes_and_catalogs/console_together_catalog_contract.rs"]
mod console_together_catalog_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_websearchapi_search_probe_contract.rs"]
mod console_websearchapi_search_probe_contract;
#[path = "consolidated_suites/console_probes_and_catalogs/console_you_search_probe_contract.rs"]
mod console_you_search_probe_contract;
