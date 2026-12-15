//! Browser approval is a provider-issued challenge. No browser storage or caller-supplied state.
use super::{session, Region};
use futures::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;
use url::Url;

#[cfg(test)]
tokio::task_local! {pub(crate) static ORIGIN:String;}
const INVALID: &str = "workbuddy_login_response_invalid";
const NETWORK: &str = "workbuddy_login_unavailable";
type Result<T> = std::result::Result<T, &'static str>;

pub(crate) struct Challenge {
    region: Region,
    client: rquest::Client,
    state: String,
}
pub(crate) struct Account {
    pub key: String,
    pub uid: String,
    pub nickname: Option<String>,
}
pub(crate) fn uid(region: Region, key: &str) -> Option<String> {
    session(region, key).ok().map(|s| s.uid)
}
fn host(region: Region) -> &'static str {
    match region {
        Region::Cn => "www.workbuddy.cn",
        Region::Global => "www.workbuddy.ai",
    }
}
fn platform(region: Region) -> &'static str {
    match region {
        Region::Cn => "workbuddy",
        Region::Global => "workbuddy-ai",
    }
}

fn checked_url(region: Region, raw: &str, state: &str) -> Result<String> {
    if raw.len() > 4096
        || state.is_empty()
        || state.len() > 1024
        || !state.bytes().all(|c| c.is_ascii_graphic())
        || !raw.starts_with(&format!("https://{}/login?", host(region)))
    {
        return Err(INVALID);
    }
    let url = Url::parse(raw).map_err(|_| INVALID)?;
    let args: Vec<_> = url.query_pairs().collect();
    if url.fragment().is_some()
        || url.as_str() != raw
        || args.len() != 2
        || !args.iter().any(|(k, v)| k == "state" && v == state)
        || !args
            .iter()
            .any(|(k, v)| k == "platform" && v == platform(region))
    {
        return Err(INVALID);
    }
    Ok(url.into())
}
impl Challenge {
    pub(crate) async fn start(region: Region) -> Result<(Self, String)> {
        let builder = crate::http_client::builder().redirect(rquest::redirect::Policy::none());
        #[cfg(test)]
        let builder = builder.no_proxy();
        let mut this = Self {
            region,
            client: builder.build().map_err(|_| NETWORK)?,
            state: String::new(),
        };
        let reply = this.request("auth/state", None).await?;
        if reply["code"] != 0 {
            return Err("workbuddy_login_start_rejected");
        }
        let data = &reply["data"];
        this.state = data["state"].as_str().ok_or(INVALID)?.to_owned();
        let url = checked_url(
            region,
            data["authUrl"].as_str().ok_or(INVALID)?,
            &this.state,
        )?;
        Ok((this, url))
    }

    async fn request(&self, path: &str, token: Option<&str>) -> Result<Value> {
        #[cfg(not(test))]
        let base = self.region.base();
        #[cfg(test)]
        let base = format!("{}/v2", ORIGIN.get());
        let url = format!("{base}/plugin/{path}");
        let mut req = if path == "auth/state" {
            self.client
                .post(url)
                .query(&[("platform", platform(self.region))])
                .header("x-domain", host(self.region))
                .header("x-custom-channel-id", "unknown")
                .json(&json!({}))
        } else {
            let get = self.client.get(url);
            if path == "account" {
                get
            } else {
                get.query(&[("state", &self.state)])
            }
        };
        if let Some(t) = token {
            req = req.bearer_auth(t).header("x-domain", host(self.region));
        } else {
            req = req.header("x-no-authorization", "true");
        }
        if token.is_none() || self.region == Region::Global {
            for key in ["x-no-user-id", "x-no-enterprise-id", "x-no-department-info"] {
                req = req.header(key, "true");
            }
        }
        let response = req
            .default_headers(false)
            .timeout(Duration::from_secs(10))
            .header("accept", "application/json")
            .header("x-requested-with", "XMLHttpRequest")
            .header("x-product", "SaaS")
            .header("x-request-id", uuid::Uuid::new_v4().simple().to_string())
            .send()
            .await
            .map_err(|_| NETWORK)?;
        match response.status().as_u16() {
            200 => {}
            401 | 403 => return Err("workbuddy_login_denied"),
            429 => return Err("workbuddy_login_rate_limited"),
            500 | 502 | 503 | 504 => return Err(NETWORK),
            _ => return Err(INVALID),
        }
        let mut stream = response.bytes_stream();
        let mut body = Vec::new();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|_| NETWORK)?;
            if body.len().saturating_add(bytes.len()) > 64 * 1024 {
                return Err(INVALID);
            }
            body.extend_from_slice(&bytes);
        }
        crate::protocol::unique_json::parse(&body).map_err(|_| INVALID)
    }

    pub(crate) async fn receive(self) -> Result<Account> {
        let mut transient_failures = 0u8;
        let token = loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let response = match self.request("auth/token", None).await {
                Ok(reply) => {
                    transient_failures = 0;
                    reply
                }
                Err("workbuddy_login_rate_limited") if transient_failures < 2 => {
                    transient_failures += 1;
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    continue;
                }
                Err(NETWORK) if transient_failures < 3 => {
                    transient_failures += 1;
                    continue;
                }
                Err(err) => return Err(err),
            };
            match response["code"].as_i64() {
                Some(11217) => continue,
                Some(0) => {}
                _ => return Err("workbuddy_login_denied"),
            }
            let data = &response["data"];
            if !data["domain"].is_null()
                && data["domain"] != ""
                && data["domain"] != host(self.region)
            {
                return Err(INVALID);
            }
            let t = data["accessToken"]
                .as_str()
                .filter(|t| {
                    !t.is_empty() && t.len() <= 16384 && t.bytes().all(|c| c.is_ascii_graphic())
                })
                .ok_or(INVALID)?;
            break t.to_owned();
        };
        let path = match self.region {
            Region::Cn => "account",
            Region::Global => "login/account",
        };
        for attempt in 0..=5 {
            let response = self.request(path, Some(&token)).await?;
            if response["code"] == 12151 && attempt < 5 {
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
            if response["code"] != 0 {
                return Err("workbuddy_login_account_unavailable");
            }
            let data = &response["data"];
            if !data["enterpriseId"].is_null() && data["enterpriseId"] != "" {
                return Err("workbuddy_login_personal_only");
            }
            let uid = data["uid"].as_str().ok_or(INVALID)?.to_owned();
            let nickname = data["nickname"]
                .as_str()
                .map(str::trim)
                .filter(|v| {
                    !v.is_empty()
                        && v.len() <= 128
                        && !v.chars().any(char::is_control)
                        && !v.contains(&token)
                })
                .map(str::to_owned);
            let realm = match self.region {
                Region::Cn => "cn",
                Region::Global => "global",
            };
            let key = json!({"realm":realm,"uid":uid,"accessToken":token}).to_string();
            session(self.region, &key).map_err(|_| INVALID)?;
            return Ok(Account { key, uid, nickname });
        }
        Err(INVALID)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workbuddy_login_url_is_region_and_challenge_bound() {
        let page = "https://www.workbuddy.cn/login?platform=workbuddy&state=s%2F1";
        assert!(checked_url(Region::Cn, page, "s/1").is_ok());
        assert!(checked_url(Region::Global, page, "s/1").is_err());
        assert!(checked_url(Region::Cn, page, "other").is_err());
        for raw in [
            format!("{page}#"),
            format!("{page}&state=s"),
            page.replace(".cn/", ".cn.evil/"),
            page.replace("https:", "http:"),
            page.replace("login?", "login/../login?"),
        ] {
            assert!(checked_url(Region::Cn, &raw, "s/1").is_err());
        }
    }
}
