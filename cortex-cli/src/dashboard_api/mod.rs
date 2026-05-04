use std::{path::PathBuf, time::Instant};

use anyhow::bail;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use tower_http::cors::{AllowOrigin, CorsLayer};

pub const DEFAULT_DASHBOARD_HOST: &str = "127.0.0.1";
pub const DEFAULT_DASHBOARD_PORT: u16 = 8787;

#[derive(Clone)]
pub struct DashboardRoute {
    pub method: &'static str,
    pub path: &'static str,
}

const ROUTES: &[DashboardRoute] = &[
    DashboardRoute {
        method: "GET",
        path: "/api/status",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/config/status",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/providers",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cli-engines",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cli-engines/validations",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/tools",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partners",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/arena/runs",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/council/plans",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cache/status",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/config/validate",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/cli-engines/probe",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/cache/refresh",
    },
];

#[derive(Clone)]
pub struct DashboardState {
    pub started_at: Instant,
    pub db_path: PathBuf,
    pub host: String,
    pub port: u16,
    pub allow_lan: bool,
}

impl DashboardState {
    pub fn new(db_path: PathBuf, host: String, port: u16, allow_lan: bool) -> Self {
        Self {
            started_at: Instant::now(),
            db_path,
            host,
            port,
            allow_lan,
        }
    }
}

#[derive(Debug)]
pub struct ApiError {
    status_code: StatusCode,
    message: String,
}

impl ApiError {
    pub fn new(status_code: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status_code,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status_code,
            Json(json!({
                "ok": false,
                "status": "error",
                "error": self.message,
            })),
        )
            .into_response()
    }
}

pub fn registered_routes() -> &'static [DashboardRoute] {
    ROUTES
}

pub fn is_local_bind_host(host: &str) -> bool {
    let lowered = host.trim().to_ascii_lowercase();
    matches!(lowered.as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]")
}

pub fn validate_bind_host(host: &str, allow_lan: bool) -> anyhow::Result<()> {
    if is_local_bind_host(host) || allow_lan {
        return Ok(());
    }
    bail!(
        "refusing non-local bind host '{host}' without --allow-lan (allowed by default: 127.0.0.1, localhost, ::1)"
    )
}

pub async fn serve_dashboard(
    db_path: PathBuf,
    host: String,
    port: u16,
    allow_lan: bool,
) -> anyhow::Result<()> {
    validate_bind_host(&host, allow_lan)?;

    let state = DashboardState::new(db_path, host.clone(), port, allow_lan);
    let app = build_router(state);

    let bind_addr = format!("{}:{}", host, port);
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;

    println!("Dashboard API listening on http://{}:{}", host, port);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

pub fn build_router(state: DashboardState) -> Router {
    Router::new()
        .route("/api/status", get(get_status))
        .route("/api/config/status", get(not_implemented_get))
        .route("/api/providers", get(not_implemented_get))
        .route("/api/cli-engines", get(not_implemented_get))
        .route(
            "/api/cli-engines/validations",
            get(not_implemented_get),
        )
        .route("/api/tools", get(not_implemented_get))
        .route("/api/partners", get(not_implemented_get))
        .route("/api/arena/runs", get(not_implemented_get))
        .route("/api/council/plans", get(not_implemented_get))
        .route("/api/cache/status", get(not_implemented_get))
        .route("/api/config/validate", post(not_implemented_post))
        .route("/api/cli-engines/probe", post(not_implemented_post))
        .route("/api/cache/refresh", post(not_implemented_post))
        .fallback(not_found)
        .layer(cors_layer())
        .with_state(state)
}

fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE])
        .allow_origin(AllowOrigin::predicate(|origin: &HeaderValue, _| {
            is_localhost_origin(origin)
        }))
}

fn is_localhost_origin(origin: &HeaderValue) -> bool {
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

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

async fn get_status(State(state): State<DashboardState>) -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "app": "cortex-partner",
        "version": env!("CARGO_PKG_VERSION"),
        "timestamp": Utc::now().to_rfc3339(),
        "uptime_seconds": state.started_at.elapsed().as_secs(),
        "db_path": state.db_path.display().to_string(),
        "feature_flags": {
            "dashboard_api": true,
            "allow_lan": state.allow_lan,
        }
    })))
}

async fn not_implemented_get() -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(json!({
        "ok": true,
        "status": "planned",
        "message": "endpoint implementation is pending in this phase"
    })))
}

async fn not_implemented_post() -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(json!({
        "ok": true,
        "status": "planned",
        "message": "endpoint implementation is pending in this phase"
    })))
}

async fn not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "ok": false,
            "status": "not_found",
            "error": "route not found"
        })),
    )
}

#[derive(Debug, Serialize)]
pub struct DashboardRouteLine {
    pub method: &'static str,
    pub path: &'static str,
}

pub fn route_lines() -> Vec<DashboardRouteLine> {
    ROUTES
        .iter()
        .map(|route| DashboardRouteLine {
            method: route.method,
            path: route.path,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_local_bind_host_rules() {
        assert!(is_local_bind_host("127.0.0.1"));
        assert!(is_local_bind_host("localhost"));
        assert!(is_local_bind_host("::1"));
        assert!(!is_local_bind_host("0.0.0.0"));
    }

    #[test]
    fn test_non_local_bind_requires_allow_lan() {
        assert!(validate_bind_host("0.0.0.0", false).is_err());
        assert!(validate_bind_host("0.0.0.0", true).is_ok());
    }

    #[test]
    fn test_localhost_origin_predicate() {
        assert!(is_localhost_origin(&HeaderValue::from_static(
            "http://localhost:3000"
        )));
        assert!(is_localhost_origin(&HeaderValue::from_static(
            "http://127.0.0.1:5173"
        )));
        assert!(!is_localhost_origin(&HeaderValue::from_static(
            "https://example.com"
        )));
    }
}
