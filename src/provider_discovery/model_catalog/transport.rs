//! Shared bounded catalog GET. Product authentication is chosen before constructing a request.
use super::{unavailable, valid_id, CatalogProvider, GatewayError, HashSet, ModelCatalog, Region};
use futures::StreamExt;
use serde_json::Value;
use std::time::Duration;

pub(super) async fn read(
    client: &rquest::Client,
    url: &str,
    key: &str,
    kind: CatalogProvider,
) -> Result<Value, GatewayError> {
    let request = client.get(url);
    let request = match kind {
        // Public directory: never attach account identity or ambient credentials.
        CatalogProvider::CommandCode => request.default_headers(false),
        CatalogProvider::WorkBuddy(region) => {
            if !cfg!(feature = "family-openai-compatible-official-api") {
                return Err(unavailable());
            }
            request
                .default_headers(false)
                .redirect(rquest::redirect::Policy::none())
                .headers(crate::protocol::workbuddy::headers(region, key)?)
        }
        CatalogProvider::Mistral { vibe: true } => request.bearer_auth(key).header(
            rquest::header::USER_AGENT,
            crate::preset::MISTRAL_VIBE_USER_AGENT,
        ),
        _ => request.bearer_auth(key),
    };
    let response = request
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .map_err(|_| unavailable())?;
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|size| size > kind.limit() as u64)
    {
        return Err(unavailable());
    }
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| unavailable())?;
        if bytes.len().saturating_add(chunk.len()) > kind.limit() {
            return Err(unavailable());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| unavailable())
}

pub(super) fn workbuddy_catalog(
    region: Region,
    body: &Value,
) -> Result<ModelCatalog, GatewayError> {
    if body["code"] != 0 {
        return Err(unavailable());
    }
    let entries = body["data"]["models"]
        .as_array()
        .filter(|items| items.len() <= 2048)
        .ok_or_else(unavailable)?;
    let mut seen = HashSet::new();
    let mut models = Vec::new();
    for item in entries {
        if item.get("disabled").is_some_and(|v| v != false) {
            continue;
        }
        if let Some(tags) = item.get("tags").filter(|v| !v.is_null()) {
            if tags.as_array().ok_or_else(unavailable)?.iter().any(|tag| {
                matches!(
                    tag.as_str(),
                    Some("text-to-image" | "image-to-image" | "text-to-video" | "image-to-video")
                )
            }) {
                continue;
            }
        }
        let id = item
            .get("id")
            .or_else(|| item.get("modelId"))
            .or_else(|| item.get("model"))
            .and_then(Value::as_str)
            .filter(|id| valid_id(id))
            .ok_or_else(unavailable)?;
        if seen.insert(id) {
            models.push(id.to_owned());
        }
    }
    if models.is_empty() {
        return Err(unavailable());
    }
    Ok(ModelCatalog {
        source_url: region.source().into(),
        account_base_url: None,
        checked_at: time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|_| unavailable())?,
        models,
        supported_endpoints: Default::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn workbuddy_catalog_binds_region_and_skips_disabled_and_media() {
        let body = json!({"code":0,"data":{"models":[{"id":"text"},{"modelId":"text"},{"model":"second"},
            {"id":"off","disabled":true},{"id":"img","tags":["text-to-image"]}]}});
        let catalog = workbuddy_catalog(Region::Cn, &body).unwrap();
        assert_eq!(catalog.models, ["text", "second"]);
        catalog
            .validate(Some(Region::Cn.id()), Region::Cn.base())
            .unwrap();
        assert!(catalog
            .validate(Some(Region::Global.id()), Region::Global.base())
            .is_err());
        for bad in [
            json!({"code":1,"data":{"models":[{"id":"a"}]}}),
            json!({"code":0,"data":{"models":[{"id":"*"}]}}),
        ] {
            assert!(workbuddy_catalog(Region::Cn, &bad).is_err());
        }
    }
}
