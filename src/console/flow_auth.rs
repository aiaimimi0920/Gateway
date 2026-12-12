//! Flow's ordinary login import persists Cookie-only material after read-only HTTP verification.
use super::{
    now_rfc3339, CreateGeminiAuthSessionInput, GeminiAuthFamily, GeminiAuthSessionManager,
    GeminiAuthSessionStatus, GeminiAuthSessionView,
};
use crate::console::manual_browser_cdp::{
    capture_manual_login_cookies, CdpCookie, ExportedWebCookie, ManualBrowserCaptureOptions,
};
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{Arc, LazyLock},
    time::Duration,
};
use tokio::sync::Semaphore;
use uuid::Uuid;

static IMPORT_SLOT: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(1)));

impl GeminiAuthSessionManager {
    pub(super) fn create_flow_session(
        self: &Arc<Self>,
        input: CreateGeminiAuthSessionInput,
    ) -> GeminiAuthSessionView {
        let now = now_rfc3339();
        let mut session = GeminiAuthSessionView {
            id: Uuid::new_v4().to_string(),
            target_family: GeminiAuthFamily::FlowWeb,
            provider_id: input.provider_id.clone(),
            status: GeminiAuthSessionStatus::WaitingUser,
            message:
                "请在普通浏览器中登录 Google Flow，进入主界面后关闭本次专用窗口；无需生成内容。"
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
                "Flow 登录导入需要 Windows 本地浏览器，同一时间只能导入一个账号。".into();
        }
        let mut finished: Vec<_> = self
            .sessions
            .iter()
            .filter(|s| {
                s.target_family == GeminiAuthFamily::FlowWeb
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
                let _permit = permit.expect("admitted Flow import");
                match capture(input).await {
                    Ok(result) => manager.update_session(&id, result.status,
                        "Flow 凭据已导入且 HTTP 只读额度请求通过；图片/视频生成仍受 fresh proof 阻塞，未发送生成请求。".into(), result.generated_drafts),
                    Err(()) => manager.update_session(&id, GeminiAuthSessionStatus::Failed,
                        "Flow 登录导入或 HTTP 只读验证失败；私人详情已省略，请重新尝试。".into(), vec![]),
                }
            });
        }
        session
    }
}

fn bundle_from_cookies(cookies: &[CdpCookie]) -> Result<String, ()> {
    if cookies.len() > 1024 {
        return Err(());
    }
    let now = time::OffsetDateTime::now_utc().unix_timestamp() as f64;
    let selected: Vec<ExportedWebCookie<'_>> = cookies
        .iter()
        .filter(|c| {
            let domain = c.domain.to_ascii_lowercase();
            matches!(
                domain.as_str(),
                ".google.com" | "flow.google.com" | ".flow.google.com"
            ) && !c.partitioned
                && (!(c.name.starts_with("__Secure-") || c.name.starts_with("__Host-")) || c.secure)
                && (!c.name.starts_with("__Host-") || (!domain.starts_with('.') && c.path == "/"))
                && (c.expires == -1.0 || c.expires > now)
        })
        .map(ExportedWebCookie::from)
        .collect();
    if selected.is_empty()
        || selected.len() > 64
        || !selected
            .iter()
            .any(|c| c.name == "__Secure-1PSID" && !c.value.is_empty() && c.path == "/")
    {
        return Err(());
    }
    let encoded = serde_json::to_string(&json!({
        "schemaVersion": 1,
        "provider": "flow-web",
        "authUser": "0",
        "cookies": selected,
    }))
    .map_err(|_| ())?;
    if encoded.len() > 32768 {
        return Err(());
    }
    Ok(encoded)
}

async fn capture(input: CreateGeminiAuthSessionInput) -> Result<GeminiAuthSessionView, ()> {
    let temp = std::env::var_os("FLOW_CAPTURE_TEMP_ROOT")
        .map(PathBuf::from)
        .or_else(|| {
            gateway_local_data::selected_root()
                .ok()
                .map(|root| root.join("runtime/flow-import"))
        })
        .filter(|path| path.is_absolute())
        .ok_or(())?;
    let cookies = capture_manual_login_cookies(ManualBrowserCaptureOptions {
        executable_env: "FLOW_CAPTURE_BROWSER_EXECUTABLE_PATH",
        target_url: "https://flow.google.com/projects",
        temp_root: temp,
        wait_origin: None,
        manual_timeout: Duration::from_secs(20 * 60),
    })
    .await
    .map_err(|_| ())?;
    let source = bundle_from_cookies(&cookies)?;
    let bytes = crate::console::google_web_json::validate_flow_bundle(&source).map_err(|_| ())?;
    let client = crate::http_client::builder()
        .redirect(rquest::redirect::Policy::none())
        .build()
        .map_err(|_| ())?;
    let refreshed = crate::upstream::flow_web::verify_import_bundle(&client, &bytes)
        .await
        .map_err(|_| ())?;
    let source = std::str::from_utf8(&refreshed).map_err(|_| ())?;
    crate::console::google_web_json::import(input, source)
        .await
        .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_bundle_requires_secure_psid_and_filters_unrelated_domains() {
        let mut cookies = vec![CdpCookie {
            name: "NID".into(),
            value: "nid_val".into(),
            domain: ".google.com".into(),
            path: "/".into(),
            expires: -1.0,
            secure: true,
            http_only: true,
            same_site: Some("None".into()),
            partitioned: false,
        }];
        assert!(bundle_from_cookies(&cookies).is_err());

        cookies.push(CdpCookie {
            name: "__Secure-1PSID".into(),
            value: "psid_val".into(),
            domain: ".google.com".into(),
            path: "/".into(),
            expires: -1.0,
            secure: true,
            http_only: true,
            same_site: Some("Lax".into()),
            partitioned: false,
        });
        let encoded = bundle_from_cookies(&cookies).unwrap();
        let validated = crate::console::google_web_json::validate_flow_bundle(&encoded).unwrap();
        let parsed: serde_json::Value = serde_json::from_slice(&validated).unwrap();
        assert_eq!(parsed["provider"], "flow-web");
        assert_eq!(parsed["cookies"].as_array().unwrap().len(), 2);
    }
}
