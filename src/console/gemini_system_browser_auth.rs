//! Gemini's opt-in normal-browser login: no automation during sign-in, no generation probe.
use super::{
    now_rfc3339, CreateGeminiAuthSessionInput, GeminiAuthBrowserMode, GeminiAuthFamily,
    GeminiAuthSessionManager, GeminiAuthSessionStatus, GeminiAuthSessionView,
};
use crate::console::{
    google_web_json,
    manual_browser_cdp::{
        capture_manual_login_cookies, CdpCookie, ExportedWebCookie, ManualBrowserCaptureOptions,
    },
};
use crate::upstream::gemini::web_reverse::{verify_import_cookies, ImportCheck, ImportRejection};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};
use tokio::sync::Semaphore;
use uuid::Uuid;

const WAIT_MESSAGE: &str = "请在打开的普通 Chrome/Edge 窗口中只登录本次要导入的账号，进入 Gemini 后关闭该浏览器窗口。Gateway 随后自动检测并导入，无需 JSON 或发送提示词；请保持此对话框打开。";
static IMPORT_SLOT: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(1)));

fn receipt_owner(owner_fingerprint: &str, secret_grant: &str) -> String {
    // Passwordless clients share a management marker, not the original receipt capability.
    // A renewed access grant can accompany this capability, but cannot replace it.
    format!(
        "{:x}",
        Sha256::digest(format!("{owner_fingerprint}\0{secret_grant}"))
    )
}

impl GeminiAuthSessionManager {
    pub fn create_system_browser_session(
        self: &Arc<Self>,
        input: CreateGeminiAuthSessionInput,
        owner_fingerprint: &str,
        secret_grant: &str,
    ) -> GeminiAuthSessionView {
        let now = now_rfc3339();
        let permit = IMPORT_SLOT.clone().try_acquire_owned();
        let mut session = GeminiAuthSessionView {
            id: Uuid::new_v4().to_string(),
            target_family: input.target_family,
            provider_id: input.provider_id.trim().into(),
            status: GeminiAuthSessionStatus::WaitingUser,
            message: WAIT_MESSAGE.into(),
            created_at: now.clone(),
            updated_at: now,
            generated_drafts: vec![],
            browser_mode: Some(GeminiAuthBrowserMode::System),
        };
        if !matches!(
            input.target_family,
            GeminiAuthFamily::GeminiWeb | GeminiAuthFamily::GeminiCanvas
        ) {
            session.status = GeminiAuthSessionStatus::Failed;
            session.message = "普通浏览器自动导入仅支持 Gemini Web 和 Canvas。".into();
        } else if !cfg!(windows) {
            session.status = GeminiAuthSessionStatus::Failed;
            session.message = "普通浏览器自动导入需要 Gateway 所在 Windows 本机的 Chrome/Edge，暂不支持远程宿主。".into();
        } else if permit.is_err() {
            session.status = GeminiAuthSessionStatus::Failed;
            session.message =
                "已有 Gemini 登录导入正在运行，请先完成或关闭该录入浏览器窗口。".into();
        }
        if session.status != GeminiAuthSessionStatus::WaitingUser {
            return session;
        }
        self.register_system_browser_session(&session, owner_fingerprint, secret_grant);
        let manager = Arc::clone(self);
        let id = session.id.clone();
        tokio::spawn(async move {
            let _permit = permit.expect("admitted Gemini login");
            manager.finish_system_browser_session(&id, capture(input).await);
        });
        session
    }

    fn register_system_browser_session(
        &self,
        session: &GeminiAuthSessionView,
        owner_fingerprint: &str,
        secret_grant: &str,
    ) {
        // Bound retained secret-bearing receipts without evicting an in-flight login;
        // evict older Failed entries before Succeeded receipts.
        let mut finished: Vec<_> = self
            .sessions
            .iter()
            .filter(|s| {
                s.browser_mode == Some(GeminiAuthBrowserMode::System)
                    && matches!(
                        s.status,
                        GeminiAuthSessionStatus::Succeeded | GeminiAuthSessionStatus::Failed
                    )
            })
            .map(|s| {
                (
                    s.id.clone(),
                    u8::from(s.status == GeminiAuthSessionStatus::Succeeded),
                    s.updated_at.clone(),
                )
            })
            .collect();
        finished.sort_by(|a, b| (a.1, &a.2).cmp(&(b.1, &b.2)));
        let remove = finished.len().saturating_sub(30);
        for (id, _, _) in finished.into_iter().take(remove) {
            self.sessions.remove(&id);
            self.system_browser_owners.remove(&id);
        }
        self.system_browser_owners.insert(
            session.id.clone(),
            receipt_owner(owner_fingerprint, secret_grant),
        );
        self.sessions.insert(session.id.clone(), session.clone());
    }

    pub fn system_browser_owned_by(
        &self,
        id: &str,
        owner_fingerprint: &str,
        secret_grant: &str,
    ) -> bool {
        self.system_browser_owners
            .get(id)
            .is_some_and(|owner| owner.value() == &receipt_owner(owner_fingerprint, secret_grant))
    }

    fn finish_system_browser_session(
        &self,
        id: &str,
        result: Result<GeminiAuthSessionView, String>,
    ) {
        match result {
            Ok(result) => self.update_session(
                id,
                GeminiAuthSessionStatus::Succeeded,
                result.message,
                result.generated_drafts,
            ),
            Err(message) => {
                self.update_session(id, GeminiAuthSessionStatus::Failed, message, vec![])
            }
        }
    }
}

fn bundle_from_cookies(cookies: &[CdpCookie], family: GeminiAuthFamily) -> Result<String, String> {
    if cookies.len() > 1024 {
        return Err("浏览器 Cookie 数量超出限制，没有导入账号。".into());
    }
    let now = time::OffsetDateTime::now_utc().unix_timestamp() as f64;
    let mut candidates: Vec<&CdpCookie> = cookies
        .iter()
        .filter(|cookie| {
            // Preserve host-only vs Domain scope; never convert partitioned or foreign cookies.
            matches!(
                cookie.domain.to_ascii_lowercase().as_str(),
                ".google.com" | "gemini.google.com" | ".gemini.google.com"
            ) && cookie.is_admissible_web_cookie(now, true)
        })
        .collect();
    candidates.sort_by_key(|cookie| {
        u8::from(!matches!(
            cookie.name.as_str(),
            "__Secure-1PSID"
                | "__Secure-1PSIDTS"
                | "__Secure-1PSIDCC"
                | "__Secure-3PSID"
                | "SAPISID"
                | "__Secure-1PAPISID"
                | "__Secure-3PAPISID"
                | "SID"
                | "HSID"
                | "SSID"
                | "APISID"
        ))
    });
    candidates.truncate(64);
    let selected: Vec<_> = candidates
        .into_iter()
        .map(ExportedWebCookie::from)
        .collect();
    let provider = match family {
        GeminiAuthFamily::GeminiWeb => "gemini-web",
        GeminiAuthFamily::GeminiCanvas => "gemini-canvas",
        _ => return Err("不支持此浏览器导入类型。".into()),
    };
    let source = json!({"schemaVersion":1,"provider":provider,"authUser":"0","cookies":selected})
        .to_string();
    google_web_json::validate_gemini_bundle(&source, family).map_err(|e| e.message)?;
    Ok(source)
}

async fn capture(input: CreateGeminiAuthSessionInput) -> Result<GeminiAuthSessionView, String> {
    let root = gateway_local_data::selected_root()
        .map_err(|_| "无法确定 Gateway 本地数据目录。".to_string())?
        .join("runtime/gemini-import");
    let cookies = capture_manual_login_cookies(ManualBrowserCaptureOptions {
        executable_env: "GEMINI_CAPTURE_BROWSER_EXECUTABLE_PATH",
        target_url: "https://gemini.google.com/app",
        temp_root: root,
        wait_origin: Some("https://gemini.google.com"),
        manual_timeout: Duration::from_secs(20 * 60),
    })
    .await
    .map_err(|code| match code {
        "browser_not_found" => "没有找到本机 Chrome/Edge，请先安装受支持的普通浏览器。".into(),
        "manual_browser_failed_or_timed_out" => {
            "录入浏览器未正常关闭或登录超时，没有导入账号。".into()
        }
        "gemini_account_control_missing" => format!("已识别 Gemini 输入区，但未识别到账号菜单。若头像已显示，请反馈此错误码，无需反复登录。未保存账号（{code}）。"),
        "gemini_composer_missing" => format!("已识别账号菜单，但未识别到 Gemini 输入区。请检查是否有待确认的弹窗。未保存账号（{code}）。"),
        "gemini_sign_in_visible" => format!("重开后仍显示 Google 登录入口或登录页面，未保存账号（{code}）。"),
        "gemini_non_default_account" => format!("录入窗口不是默认账号页面，请只登录要导入的一个账号。未保存账号（{code}）。"),
        "gemini_verification_visible" => format!("检测到 Google 安全验证，请在专用录入窗口完成验证。未保存账号（{code}）。"),
        "gemini_app_page_missing" => format!("重开后未找到 Gemini 应用页，请检查是否进入了 gemini.google.com/app。未保存账号（{code}）。"),
        "gemini_app_not_ready" => format!("等待 Gemini 页面加载超时，未识别到账号菜单和输入区。未保存账号（{code}）。"),
        "gemini_login_check_failed" => format!("无法读取 Gemini 页面的登录标志，未保存账号。这不表示账号已退出（{code}）。"),
        "profile_identity_changed" | "profile_not_local_disk" | "profile_path_encoding" => {
            format!("无法确认两次启动使用同一个本机浏览器目录，已停止导入（{code}）。")
        }
        _ => format!("无法读取或清理本次录入浏览器，没有导入账号（{code}）。"),
    })?;
    let source = bundle_from_cookies(&cookies, input.target_family)?;
    let state = google_web_json::validate_gemini_bundle(&source, input.target_family)
        .map_err(|e| e.message)?;
    let check = verify_import_cookies(&state).await;
    prepare_account(check, google_web_json::import(input, &source)).await
}

async fn prepare_account(
    check: Result<ImportCheck, ImportRejection>,
    store: impl std::future::Future<Output = Result<GeminiAuthSessionView, crate::error::GatewayError>>,
) -> Result<GeminiAuthSessionView, String> {
    // Do not poll the object write before ruling out an explicit sign-in rejection.
    // A successful receipt remains a draft; only the separate authorized CAS saves it.
    let check = check.map_err(|rejection| match rejection {
        ImportRejection::SignInRequired => {
            "Google 要求重新登录，未保存账号（gemini_web_session_invalid）。"
        }
        ImportRejection::InvalidMaterial => {
            "Gemini 登录材料无效，未保存账号（gemini_web_http_cookie_chain_invalid）。"
        }
    })?;
    let mut result = store.await.map_err(|e| e.message)?;
    let connection = match check {
        ImportCheck::Verified => "Gemini 网页连接正常，未测试聊天或生成。".to_owned(),
        ImportCheck::Timeout => "请求超时，请检查 Gateway 的网络和代理设置（gemini_import_http_timeout）。".into(),
        ImportCheck::NetworkFailed => "连接失败，请检查 Gateway 的网络和代理设置（gemini_import_http_network_failed）。".into(),
        ImportCheck::ClientUnavailable => "无法初始化 HTTP 客户端（gemini_import_http_client_unavailable）。".into(),
        ImportCheck::Challenge => "Google 对 Gateway 的请求显示了安全验证，当前连接可能无法使用（gemini_web_browser_challenge_required）。".into(),
        ImportCheck::UnexpectedRedirect => "收到未预期的跳转，未继续访问（gemini_web_unexpected_redirect）。".into(),
        ImportCheck::HttpStatus(status) => format!("Gemini 返回 HTTP {status}，尚未确认可用。"),
        ImportCheck::Incomplete => "未取得完整的 Gemini 页面信息，尚未确认可用（gemini_import_bootstrap_incomplete）。".into(),
    };
    result.message = format!("浏览器已确认登录，账号草稿已准备好。联网检测：{connection}");
    Ok(result)
}

#[cfg(test)]
#[path = "gemini_system_browser_auth_tests.rs"]
mod tests;
