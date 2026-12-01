//! Per-provider model directory item admission rules extracted to keep `model_catalog.rs` concise.
use super::CatalogProvider;
use serde_json::Value;

pub(super) fn accepts_item(kind: CatalogProvider, item: &Value, id: &str) -> bool {
    if matches!(kind, CatalogProvider::Agnes) && !crate::protocol::agnes::text_model(id) {
        return false;
    }
    if matches!(kind, CatalogProvider::AmdRadeon)
        && !crate::protocol::amd_radeon::catalog_accepts_item(item)
    {
        return false;
    }
    if let CatalogProvider::OpenCodeMetered | CatalogProvider::OpenCodeGo = kind {
        let prod = if matches!(kind, CatalogProvider::OpenCodeGo) {
            crate::protocol::opencode::Product::Go
        } else {
            crate::protocol::opencode::Product::Metered
        };
        if !crate::protocol::opencode::catalog::catalog_accepts_item(prod, item) {
            return false;
        }
    }
    if matches!(kind, CatalogProvider::SenseNova)
        && (!crate::protocol::sensenova::text_model(id)
            || !item["output_modalities"]
                .as_array()
                .is_some_and(|m| m.iter().any(|v| v == "text")))
    {
        return false;
    }
    true
}

pub(super) fn commandcode_has_supported_route(item: &Value) -> bool {
    item["supported_endpoints"]
        .as_array()
        .is_some_and(|routes| {
            routes.iter().any(|route| {
                matches!(
                    route.as_str(),
                    Some("/chat/completions" | "/responses" | "/messages" | "/systemone")
                )
            })
        })
}
