use axum::body::{Body, Bytes};
use axum::extract::Path;
use axum::http::{
    header::{self, CACHE_CONTROL, CONTENT_SECURITY_POLICY},
    HeaderMap, HeaderValue, Response, StatusCode,
};
use axum::response::{IntoResponse, Redirect};
use gateway_embedded_ui::get_asset;
use mime_guess::from_path;

const INDEX_PATH: &str = "index.html";
const HTML_CACHE_CONTROL: &str = "no-store";
const IMMUTABLE_ASSET_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";
const CONTENT_SECURITY_POLICY_VALUE: &str = "default-src 'self'; base-uri 'self'; frame-ancestors 'none'; img-src 'self' data:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self' http: https: ws: wss:";
const PERMISSIONS_POLICY_VALUE: &str =
    "accelerometer=(), camera=(), geolocation=(), gyroscope=(), microphone=(), payment=(), usb=()";

pub async fn redirect_ui_root() -> Redirect {
    Redirect::permanent("/ui/")
}

pub async fn serve_ui_index() -> Response<Body> {
    serve_index()
}

pub async fn serve_ui_path(Path(path): Path<String>, headers: HeaderMap) -> Response<Body> {
    let Some(normalized) = normalize_requested_path(&path) else {
        return not_found();
    };
    if let Some(response) = serve_embedded_asset(&normalized, accepts_brotli(&headers)) {
        return response;
    }
    if normalized.starts_with("static/") || last_segment_has_dot(&normalized) {
        return not_found();
    }
    serve_index()
}

fn serve_index() -> Response<Body> {
    serve_embedded_asset(INDEX_PATH, false).unwrap_or_else(not_found)
}

fn accepts_brotli(headers: &HeaderMap) -> bool {
    let mut wildcard = false;
    for item in headers
        .get_all(header::ACCEPT_ENCODING)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
    {
        let mut fields = item.split(';').map(str::trim);
        let coding = fields.next().unwrap_or_default();
        let allowed = match fields.next() {
            None => true,
            Some(parameter) => {
                parameter.split_once('=').is_some_and(|(key, value)| {
                    let value = value.trim();
                    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
                    key.trim().eq_ignore_ascii_case("q")
                        && fraction.len() <= 3
                        && fraction.bytes().all(|b| b.is_ascii_digit())
                        && ((whole == "1" && fraction.bytes().all(|b| b == b'0'))
                            || (whole == "0" && fraction.bytes().any(|b| b != b'0')))
                }) && fields.next().is_none()
            }
        };
        if coding.eq_ignore_ascii_case("br") {
            return allowed;
        }
        if coding == "*" {
            wildcard = allowed;
        }
    }
    wildcard
}

fn serve_embedded_asset(path: &str, accepts_br: bool) -> Option<Response<Body>> {
    let html_shell = path == INDEX_PATH;
    let variant = gateway_embedded_ui::brotli_asset(path);
    let encoded = variant.filter(|_| accepts_br);
    let bytes = if let Some(bytes) = encoded {
        Bytes::from_static(bytes)
    } else {
        match get_asset(path)? {
            std::borrow::Cow::Borrowed(static_slice) => Bytes::from_static(static_slice),
            std::borrow::Cow::Owned(vec) => Bytes::from(vec),
        }
    };
    let mut response = Response::new(Body::from(bytes));
    if variant.is_some() {
        response
            .headers_mut()
            .insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    }
    if encoded.is_some() {
        response
            .headers_mut()
            .insert(header::CONTENT_ENCODING, HeaderValue::from_static("br"));
    }
    *response.status_mut() = StatusCode::OK;

    let content_type = if html_shell {
        "text/html; charset=utf-8".to_string()
    } else {
        from_path(path)
            .first_or_octet_stream()
            .essence_str()
            .to_string()
    };
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type).expect("valid embedded asset content-type"),
    );
    response.headers_mut().insert(
        CACHE_CONTROL,
        HeaderValue::from_static(if html_shell {
            HTML_CACHE_CONTROL
        } else {
            IMMUTABLE_ASSET_CACHE_CONTROL
        }),
    );
    apply_security_headers(&mut response, html_shell);
    Some(response)
}

fn apply_security_headers(response: &mut Response<Body>, html_shell: bool) {
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
        .headers_mut()
        .insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response.headers_mut().insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static(PERMISSIONS_POLICY_VALUE),
    );
    if html_shell {
        response.headers_mut().insert(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CONTENT_SECURITY_POLICY_VALUE),
        );
    }
}

fn normalize_requested_path(path: &str) -> Option<String> {
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() {
        return Some(INDEX_PATH.to_string());
    }
    let mut segments = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.starts_with('.')
            || segment.contains('\\')
        {
            return None;
        }
        segments.push(segment);
    }
    Some(segments.join("/"))
}

fn last_segment_has_dot(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .map(|segment| segment.contains('.'))
        .unwrap_or(false)
}

fn not_found() -> Response<Body> {
    (StatusCode::NOT_FOUND, "Not Found").into_response()
}
