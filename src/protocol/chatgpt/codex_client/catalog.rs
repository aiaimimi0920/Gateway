//! Account catalog metadata is not a successful-generation attestation.
use super::*;
use serde::Serialize;

pub mod capabilities;
mod latest_version;

pub struct Catalog {
    pub client_version: String,
    pub models: Vec<Model>,
    pub capabilities: capabilities::Snapshot,
}

#[derive(Serialize)]
pub struct Model {
    pub(crate) slug: String,
    visibility: Option<String>,
    supported_in_api: Option<bool>,
}

pub async fn fetch(
    client: &rquest::Client,
    token: &str,
    account: &str,
) -> Result<Catalog, GatewayError> {
    let (client_version, body) = body(client, token, account).await?;
    parse(&body, account, client_version)
}

pub(super) async fn body(
    client: &rquest::Client,
    token: &str,
    account: &str,
) -> Result<(String, Value), GatewayError> {
    body_from_endpoints(client, latest_version::URL, BASE_URL, token, account).await
}

// Only fixed official origins reach this seam in production; tests use loopback servers.
async fn body_from_endpoints(
    client: &rquest::Client,
    version_url: &str,
    base_url: &str,
    token: &str,
    account: &str,
) -> Result<(String, Value), GatewayError> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let version = latest_version::fetch(client, version_url).await?;
    let response = client
        .get(format!(
            "{}/models?client_version={version}",
            base_url.trim_end_matches('/')
        ))
        .bearer_auth(token)
        .header("Chatgpt-Account-Id", account)
        .header("Originator", "codex_cli_rs")
        .header(
            "User-Agent",
            format!("codex_cli_rs/{version} (Windows; x86_64) (model-catalog-refresh)"),
        )
        // Account credentials never follow a redirect, including to another official origin.
        .redirect(rquest::redirect::Policy::none())
        .timeout(deadline.saturating_duration_since(std::time::Instant::now()))
        .send()
        .await
        .map_err(|_| GatewayError::service_unavailable("Cannot read ChatGPT model catalog"))?;
    if !response.status().is_success() {
        return Err(GatewayError::bad_request(format!(
            "ChatGPT model catalog HTTP {}",
            response.status().as_u16()
        )));
    }
    Ok((version, read_json(response).await?))
}

fn parse(body: &Value, account: &str, client_version: String) -> Result<Catalog, GatewayError> {
    let slugs = catalog_models(body)?;
    let mut entries = std::collections::HashMap::new();
    for entry in body["models"].as_array().expect("validated catalog") {
        if let Some(slug) = entry["slug"].as_str().filter(|s| valid_slug(s)) {
            entries.entry(slug).or_insert(entry);
        }
    }
    let mut projected = std::collections::BTreeMap::new();
    let models = slugs
        .into_iter()
        .map(|slug| {
            let entry = entries[slug.as_str()];
            if let Some(caps) = capabilities::Capabilities::project(entry) {
                projected.insert(slug.clone(), caps);
            }
            Model {
                slug,
                visibility: entry["visibility"]
                    .as_str()
                    .filter(|v| v.len() <= 64)
                    .map(str::to_owned),
                supported_in_api: entry["supported_in_api"].as_bool(),
            }
        })
        .collect();
    Ok(Catalog {
        client_version,
        models,
        capabilities: capabilities::Snapshot::new(account, projected),
    })
}

#[cfg(test)]
mod tests;
