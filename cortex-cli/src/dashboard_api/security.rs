use anyhow::bail;
use axum::http::{HeaderValue, Method, header};
use tower_http::cors::{AllowOrigin, CorsLayer};

pub const MAX_TEXT_FIELD: usize = 160;

pub fn is_local_bind_host(host: &str) -> bool {
    let lowered = host.trim().to_ascii_lowercase();
    matches!(
        lowered.as_str(),
        "127.0.0.1" | "localhost" | "::1" | "[::1]"
    )
}

pub fn validate_bind_host(host: &str, allow_lan: bool) -> anyhow::Result<()> {
    if is_local_bind_host(host) || allow_lan {
        return Ok(());
    }
    bail!(
        "refusing non-local bind host '{host}' without --allow-lan (allowed by default: 127.0.0.1, localhost, ::1)"
    )
}

pub fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE])
        .allow_origin(AllowOrigin::predicate(|origin: &HeaderValue, _| {
            is_localhost_origin(origin)
        }))
}

pub fn is_localhost_origin(origin: &HeaderValue) -> bool {
    let Ok(origin_str) = origin.to_str() else {
        return false;
    };
    let lowered = origin_str.to_ascii_lowercase();
    lowered.starts_with("http://localhost")
        || lowered.starts_with("https://localhost")
        || lowered.starts_with("http://127.0.0.1")
        || lowered.starts_with("https://127.0.0.1")
        || lowered.starts_with("http://[::1]")
        || lowered.starts_with("https://[::1]")
}

pub fn env_enabled(var: &str) -> bool {
    std::env::var(var)
        .map(|value| {
            let lowered = value.trim().to_ascii_lowercase();
            lowered == "1" || lowered == "true" || lowered == "yes" || lowered == "on"
        })
        .unwrap_or(false)
}

pub fn cap_text(value: Option<String>) -> Option<String> {
    value.map(|text| text.chars().take(MAX_TEXT_FIELD).collect())
}
