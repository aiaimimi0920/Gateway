//! OpenCode 匿名免费层的线路身份：免费模型判定、`<env>` 块、官方 prompt 与匿名请求头。
//!
//! 这些内容只描述「上游认识的官方 CLI 长什么样」，与工具别名表分开维护。

use rquest::header::{HeaderMap, HeaderValue};

use super::{OFFICIAL_PROMPT, PUBLIC_TOKEN, SKILLS};
use crate::protocol::opencode::EndpointKind;

/// 免费模型判定：`-free` 后缀（`opencode/*-free`）与不带后缀的免费模型。
pub(crate) fn is_free_model(model: &str) -> bool {
    let model = model.trim();
    let bare = model
        .rsplit('/')
        .next()
        .unwrap_or(model)
        .to_ascii_lowercase();
    bare == "big-pickle" || bare.ends_with("-free")
}

/// 渲染官方 `<env>` 块。工作日/日期由 unix 时间戳换算，避免额外依赖。
pub(crate) fn environment_block(model: &str, workdir: &str, unix_secs: i64) -> String {
    let api_model = model
        .trim()
        .strip_prefix("opencode/")
        .unwrap_or(model.trim());
    let api_model = if api_model.is_empty() {
        "unknown"
    } else {
        api_model
    };
    let directory = if workdir.trim().is_empty() {
        "/workspace"
    } else {
        workdir.trim()
    };
    let platform = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    };
    [
        format!("You are powered by the model named {api_model}. The exact model ID is opencode/{api_model}"),
        "Here is some useful information about the environment you are running in:".to_owned(),
        "<env>".to_owned(),
        format!("  Working directory: {directory}"),
        format!("  Workspace root folder: {directory}"),
        "  Is directory a git repo: yes".to_owned(),
        format!("  Platform: {platform}"),
        format!("  Today's date: {}", utc_date(unix_secs)),
        "</env>".to_owned(),
    ]
    .join("\n")
}

/// 官方 system prompt + 环境块 + skills 清单。
pub(crate) fn preamble(model: &str) -> String {
    let workdir = std::env::current_dir()
        .ok()
        .map(|p| p.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"))
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| "/workspace".to_owned());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    format!(
        "{OFFICIAL_PROMPT}\n\n{}\n\n{SKILLS}",
        environment_block(model, &workdir, now)
    )
}

/// unix 秒 -> `Mon Jan 02 2006`（UTC），与官方 CLI 的日期布局一致。
fn utc_date(unix_secs: i64) -> String {
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = unix_secs.div_euclid(86_400);
    let weekday = WEEKDAYS[(days + 4).rem_euclid(7) as usize];
    let (year, month, day) = civil_from_days(days);
    format!("{weekday} {} {day:02} {year}", MONTHS[(month - 1) as usize])
}

/// Howard Hinnant 的 `civil_from_days`，避免引入日期依赖。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 每请求伪造 40-hex project；`/inference` 路径要求带前导零的 40 位 hex。
pub(crate) fn fresh_project_id() -> String {
    hex::encode(rand::random::<[u8; 20]>())
}

/// 覆写鉴权与 project 头，使其匹配官方 CLI 的匿名免费层。
pub(crate) fn override_anonymous(headers: &mut HeaderMap, endpoint: EndpointKind, project: &str) {
    if let Ok(value) = HeaderValue::from_str(project) {
        headers.insert("x-opencode-project", value);
    }
    if matches!(endpoint, EndpointKind::Messages) {
        headers.insert("x-api-key", HeaderValue::from_static(PUBLIC_TOKEN));
        headers.remove("authorization");
        return;
    }
    headers.insert("authorization", HeaderValue::from_static("Bearer public"));
}
