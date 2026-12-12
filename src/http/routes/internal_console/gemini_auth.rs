//! Explicit browser mode and offline import share the same target, grant and revision boundary.
use super::*;
use crate::console::gemini_auth_sessions::GeminiAuthBrowserMode;

pub async fn create_gemini_auth_session(
    State(state): State<Arc<AppState>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    OptionalBearerToken(token): OptionalBearerToken,
    headers: HeaderMap,
    Json(body): Json<CreateGeminiAuthSessionRequest>,
) -> Result<Response, GatewayError> {
    let request = console_request_context(&headers, connect_info.as_ref());
    let actor = state.console_auth.authenticate_management_token(
        &request,
        required_console_management_token(token.as_deref(), &headers)?,
    )?;
    let provider_id = body.provider_id.trim();
    if provider_id.is_empty() {
        return Err(
            GatewayError::bad_request("Gemini auth session providerId is required.")
                .with_code("console_gemini_auth_provider_required"),
        );
    }
    let snapshot = state.route_config.snapshot();
    let provider = snapshot
        .document()
        .providers
        .iter()
        .find(|provider| provider.id == provider_id)
        .ok_or_else(|| GatewayError::not_found("网页登录导入的目标服务商不存在。"))?;
    if !body
        .target_family
        .matches_provider_preset(provider.preset.as_deref().unwrap_or_default())
    {
        return Err(
            GatewayError::bad_request("网页登录导入类型与目标服务商模板不匹配。")
                .with_code("console_web_auth_provider_mismatch"),
        );
    }
    if body
        .account_label
        .as_deref()
        .is_some_and(|label| label.chars().count() > 128 || label.chars().any(char::is_control))
    {
        return Err(GatewayError::bad_request(
            "账号名称不能超过 128 个字符或包含控制字符。",
        ));
    }
    let system = body.browser_mode == Some(GeminiAuthBrowserMode::System);
    let secret_grant = headers
        .get("x-secret-grant")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if system
        && (body.web_session_json.is_some()
            || !matches!(
                body.target_family,
                GeminiAuthFamily::GeminiWeb | GeminiAuthFamily::GeminiCanvas
            ))
    {
        return Err(GatewayError::bad_request(
            "普通浏览器模式仅支持 Gemini Web/Canvas，不能同时提交 JSON。",
        ));
    }
    let input = CreateGeminiAuthSessionInput {
        target_family: body.target_family,
        provider_id: provider_id.to_string(),
        account_label: body.account_label,
    };
    if system || body.web_session_json.is_some() {
        state
            .console_auth
            .verify_secret_grant(&request, &actor, secret_grant)?;
        if body.expected_revision.as_deref() != Some(snapshot.revision().id()) {
            return Err(GatewayError::conflict("配置已改变，请重新打开账号导入。"));
        }
        let origin = match input.target_family {
            GeminiAuthFamily::AistudioWeb => "https://aistudio.google.com",
            GeminiAuthFamily::FlowmusicWeb => "https://www.flowmusic.app",
            GeminiAuthFamily::FlowWeb => "https://flow.google.com",
            GeminiAuthFamily::StitchWeb => "https://stitch.withgoogle.com",
            _ => "https://gemini.google.com",
        };
        if provider.base_url.trim_end_matches('/') != origin {
            return Err(GatewayError::bad_request(
                "网页会话导入仅支持对应服务的官方地址。",
            ));
        }
    }
    let session = if system {
        gemini_auth_session_manager().create_system_browser_session(
            input,
            actor.token_fingerprint(),
            secret_grant,
        )
    } else if let Some(source) = body.web_session_json {
        if input.target_family == GeminiAuthFamily::FlowmusicWeb {
            crate::console::gemini_auth_sessions::import_flowmusic_session(input, &source).await?
        } else {
            crate::console::google_web_json::import(input, &source).await?
        }
    } else {
        if body.expected_revision.is_some() {
            return Err(GatewayError::bad_request(
                "网页 JSON 导入缺少 webSessionJson；不会回退到网页登录。",
            ));
        }
        // Existing remote/legacy helper clients retain their original explicit API contract.
        gemini_auth_session_manager().create_session(input)
    };
    Ok(json_with_no_store(
        serde_json::json!({ "session": session }),
    ))
}
