//! FlowMusic's Supabase session is a credential, not Google cookies or an official API key.
use super::{
    now_rfc3339, CreateGeminiAuthSessionInput, GeminiAuthFamily, GeminiAuthSessionManager,
    GeminiAuthSessionStatus, GeminiAuthSessionView, GeminiGeneratedCredentialDraft,
};
use crate::{
    console::manual_browser_cdp::{
        capture_manual_login_cookies, CdpCookie, ManualBrowserCaptureOptions,
    },
    error::GatewayError,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, LazyLock},
    time::Duration,
};
use tokio::sync::Semaphore;
use uuid::Uuid;

static IMPORT_SLOT: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(1)));

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Material {
    schema_version: u8,
    provider: String,
    access_token: String,
    refresh_token: Option<String>,
}

fn invalid() -> GatewayError {
    GatewayError::bad_request("FlowMusic 会话 JSON 无效；仅接受该服务的 accessToken 和可选 refreshToken，不接受完整浏览器状态。")
        .with_code("console_flowmusic_session_invalid")
}

fn prepare(
    input: CreateGeminiAuthSessionInput,
    source: &str,
) -> Result<(GeminiAuthSessionView, String, Vec<u8>), GatewayError> {
    if input.target_family != GeminiAuthFamily::FlowmusicWeb || source.len() > 24 * 1024 {
        return Err(invalid());
    }
    let material: Material = serde_json::from_str(source).map_err(|_| invalid())?;
    let valid_token = |token: &str, max| {
        !token.is_empty()
            && token.len() <= max
            && token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    if material.schema_version != 1
        || material.provider != "flowmusic-web"
        || !valid_token(&material.access_token, 16384)
        || material
            .refresh_token
            .as_ref()
            .is_some_and(|token| !valid_token(token, 4096))
    {
        return Err(invalid());
    }
    let id = Uuid::new_v4().to_string();
    let key = format!("credential-runtime/flowmusic/{id}/http-session.json");
    let bytes = serde_json::to_vec(&material).map_err(|_| invalid())?;
    let now = now_rfc3339();
    Ok((
        GeminiAuthSessionView {
            id: id.clone(),
            target_family: input.target_family,
            provider_id: input.provider_id.clone(),
            status: GeminiAuthSessionStatus::Succeeded,
            message: "FlowMusic 登录材料已导入草稿；保存后生效，尚未验证音乐生成。".into(),
            created_at: now.clone(),
            updated_at: now,
            browser_mode: None,
            generated_drafts: vec![GeminiGeneratedCredentialDraft {
                provider_id: input.provider_id,
                credential: json!({"id":format!("flowmusic-web-{id}"),"account_name":input.account_label.as_deref().unwrap_or("FlowMusic Web"),
                "enabled":true,"runtime_state_object_key":key,"supported_models":["producer:standard"],"model_selection":{"fetched":[],"manual":["producer:standard"]},"scheduled_probe_enabled":false}),
                secret_edits: vec![],
            }],
        },
        key,
        bytes,
    ))
}

pub async fn import(
    input: CreateGeminiAuthSessionInput,
    source: &str,
) -> Result<GeminiAuthSessionView, GatewayError> {
    let (session, key, bytes) = prepare(input, source)?;
    let failed = || {
        GatewayError::service_unavailable("无法保存 FlowMusic 凭据，请检查存储配置。")
            .with_code("flowmusic_session_storage_failed")
    };
    crate::object_storage::gateway_object_storage()
        .map_err(|_| failed())?
        .put_bytes(&key, bytes, "application/json")
        .await
        .map_err(|_| failed())?;
    Ok(session)
}

impl GeminiAuthSessionManager {
    pub(super) fn create_flowmusic_session(
        self: &Arc<Self>,
        input: CreateGeminiAuthSessionInput,
    ) -> GeminiAuthSessionView {
        let now = now_rfc3339();
        let mut session = GeminiAuthSessionView {
            id: Uuid::new_v4().to_string(),
            target_family: input.target_family,
            provider_id: input.provider_id.clone(),
            status: GeminiAuthSessionStatus::WaitingUser,
            message: "请在普通浏览器中登录 FlowMusic，进入主界面后关闭本次专用窗口；无需生成音乐。"
                .into(),
            created_at: now.clone(),
            updated_at: now,
            generated_drafts: vec![],
            browser_mode: None,
        };
        let permit = IMPORT_SLOT.clone().try_acquire_owned();
        if !cfg!(windows) || permit.is_err() {
            session.status = GeminiAuthSessionStatus::Failed;
            session.message =
                "FlowMusic 登录导入需要 Windows 本地浏览器，且同一时间只能导入一个账号。".into();
        }
        // Retain at most 32 receipts for this family; never evict an in-flight import.
        let mut finished: Vec<_> = self
            .sessions
            .iter()
            .filter(|s| {
                s.target_family == GeminiAuthFamily::FlowmusicWeb
                    && matches!(
                        s.status,
                        GeminiAuthSessionStatus::Succeeded | GeminiAuthSessionStatus::Failed
                    )
            })
            .map(|s| (s.id.clone(), s.updated_at.clone()))
            .collect();
        finished.sort_by(|a, b| a.1.cmp(&b.1));
        let remove = finished.len().saturating_sub(30);
        for (id, _) in finished.into_iter().take(remove) {
            self.sessions.remove(&id);
        }
        self.sessions.insert(session.id.clone(), session.clone());
        if session.status == GeminiAuthSessionStatus::WaitingUser {
            let manager = Arc::clone(self);
            let id = session.id.clone();
            tokio::spawn(async move {
                let _permit = permit.expect("admitted FlowMusic import");
                match capture(input).await {
                    Ok(result) => manager.update_session(
                        &id,
                        result.status,
                        result.message,
                        result.generated_drafts,
                    ),
                    Err(()) => manager.update_session(
                        &id,
                        GeminiAuthSessionStatus::Failed,
                        "FlowMusic 登录导入失败或超时；私人详情已省略，请重新尝试。".into(),
                        vec![],
                    ),
                }
            });
        }
        session
    }
}

fn is_supabase_auth_base(base: &str) -> bool {
    const PREFIX: &str = "sb-";
    const SUFFIX: &str = "-auth-token";
    base.len() > PREFIX.len() + SUFFIX.len()
        && base.starts_with(PREFIX)
        && base.ends_with(SUFFIX)
        && base[PREFIX.len()..base.len() - SUFFIX.len()]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn parse_supabase_cookie_name(name: &str) -> Option<(&str, usize)> {
    if let Some((base, suffix)) = name.rsplit_once('.') {
        if !suffix.is_empty()
            && suffix.bytes().all(|b| b.is_ascii_digit())
            && is_supabase_auth_base(base)
        {
            return Some((base, suffix.parse().ok()?));
        }
    }
    is_supabase_auth_base(name).then_some((name, 0))
}

fn session_json_from_cookies(cookies: &[CdpCookie]) -> Result<String, ()> {
    if cookies.len() > 1024 {
        return Err(());
    }
    let mut group_order: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, BTreeMap<usize, String>> = BTreeMap::new();

    for cookie in cookies {
        let host = cookie.domain.trim_start_matches('.').to_ascii_lowercase();
        if !matches!(host.as_str(), "flowmusic.app" | "www.flowmusic.app") {
            continue;
        }
        let Some((base, index)) = parse_supabase_cookie_name(&cookie.name) else {
            continue;
        };
        if cookie.value.len() > 32768 {
            continue;
        }
        if index > 16 {
            return Err(());
        }
        if !groups.contains_key(base) {
            group_order.push(base.to_string());
        }
        let chunks = groups.entry(base.to_string()).or_default();
        if chunks.contains_key(&index) {
            return Err(());
        }
        let decoded = percent_encoding::percent_decode_str(&cookie.value)
            .decode_utf8()
            .map_err(|_| ())?
            .into_owned();
        chunks.insert(index, decoded);
    }

    for key in group_order {
        let Some(chunks) = groups.get(&key) else {
            continue;
        };
        if chunks
            .keys()
            .enumerate()
            .any(|(expected, actual)| *actual != expected)
        {
            continue;
        }
        let mut combined: String = chunks.values().map(String::as_str).collect();
        if combined.len() > 32768 {
            return Err(());
        }
        let parsed = (|| -> Option<String> {
            if let Some(encoded_b64) = combined.strip_prefix("base64-") {
                let bytes = URL_SAFE_NO_PAD
                    .decode(encoded_b64.trim_end_matches('='))
                    .ok()?;
                combined = String::from_utf8(bytes).ok()?;
            }
            let mut session: Value = serde_json::from_str(&combined).ok()?;
            if let Some(nested) = session.as_str() {
                session = serde_json::from_str(nested).ok()?;
            }
            let inner = session
                .get("currentSession")
                .or_else(|| session.get("session"))
                .unwrap_or(&session);
            let access_token = inner.get("access_token")?.as_str()?;
            let refresh_token = inner.get("refresh_token").and_then(Value::as_str);
            let mut body = json!({
                "schemaVersion": 1,
                "provider": "flowmusic-web",
                "accessToken": access_token,
            });
            if let Some(rt) = refresh_token {
                body["refreshToken"] = json!(rt);
            }
            let serialized = serde_json::to_string(&body).ok()?;
            let probe_input = CreateGeminiAuthSessionInput {
                target_family: GeminiAuthFamily::FlowmusicWeb,
                provider_id: "probe".into(),
                account_label: None,
            };
            prepare(probe_input, &serialized).ok()?;
            Some(serialized)
        })();
        if let Some(valid_json) = parsed {
            return Ok(valid_json);
        }
    }
    Err(())
}

async fn capture(input: CreateGeminiAuthSessionInput) -> Result<GeminiAuthSessionView, ()> {
    let temp = std::env::var_os("FLOWMUSIC_CAPTURE_TEMP_ROOT")
        .map(PathBuf::from)
        .or_else(|| {
            gateway_local_data::selected_root()
                .ok()
                .map(|root| root.join("runtime/flowmusic-import"))
        })
        .filter(|path| path.is_absolute())
        .ok_or(())?;
    let cookies = capture_manual_login_cookies(ManualBrowserCaptureOptions {
        executable_env: "FLOWMUSIC_CAPTURE_BROWSER_EXECUTABLE_PATH",
        target_url: "https://www.flowmusic.app/",
        temp_root: temp,
        wait_origin: None,
        manual_timeout: Duration::from_secs(20 * 60),
    })
    .await
    .map_err(|_| ())?;
    let source = session_json_from_cookies(&cookies)?;
    if source.len() > 24 * 1024 {
        return Err(());
    }
    import(input, &source).await.map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> CreateGeminiAuthSessionInput {
        CreateGeminiAuthSessionInput {
            target_family: GeminiAuthFamily::FlowmusicWeb,
            provider_id: "chosen".into(),
            account_label: Some("手测".into()),
        }
    }
    #[test]
    fn session_secrets_are_separated_and_models_are_manual_music_only() {
        let (receipt, _, bytes) = prepare(input(), r#"{"schemaVersion":1,"provider":"flowmusic-web","accessToken":"fixture.access.token","refreshToken":"refresh-fixture"}"#).unwrap();
        let draft = &receipt.generated_drafts[0];
        assert_eq!(
            draft.credential["supported_models"],
            json!(["producer:standard"])
        );
        assert!(!draft.credential.to_string().contains("fixture"));
        assert!(draft.secret_edits.is_empty());
        assert!(String::from_utf8(bytes)
            .unwrap()
            .contains("refresh-fixture"));
        assert_eq!(draft.provider_id, "chosen");
    }
    #[test]
    fn rejects_foreign_state_injection_and_oversized_json() {
        for source in [
            r#"{"schemaVersion":1,"provider":"gemini-web","accessToken":"fixture"}"#,
            r#"{"schemaVersion":1,"provider":"flowmusic-web","accessToken":"a\r\nb"}"#,
            r#"{"schemaVersion":1,"provider":"flowmusic-web","accessToken":"fixture","origins":[]}"#,
        ] {
            assert!(prepare(input(), source).is_err());
        }
        assert!(prepare(input(), &" ".repeat(24577)).is_err());
    }
    #[test]
    fn reassembles_chunked_base64url_supabase_cookies() {
        let payload = URL_SAFE_NO_PAD.encode(
            r#"{"currentSession":{"access_token":"tok.part.one","refresh_token":"ref_two"}}"#,
        );
        let full = format!("base64-{payload}");
        let mid = full.len() / 2;
        let cookies = vec![
            CdpCookie {
                name: "sb-proj123-auth-token.1".into(),
                value: full[mid..].to_string(),
                domain: ".flowmusic.app".into(),
                path: "/".into(),
                expires: -1.0,
                secure: true,
                http_only: false,
                same_site: Some("Lax".into()),
                partitioned: false,
            },
            CdpCookie {
                name: "sb-proj123-auth-token.0".into(),
                value: full[..mid].to_string(),
                domain: "www.flowmusic.app".into(),
                path: "/".into(),
                expires: -1.0,
                secure: true,
                http_only: false,
                same_site: Some("Lax".into()),
                partitioned: false,
            },
        ];
        let extracted = session_json_from_cookies(&cookies).unwrap();
        let (receipt, _, _) = prepare(input(), &extracted).unwrap();
        assert_eq!(receipt.status, GeminiAuthSessionStatus::Succeeded);
    }
}
