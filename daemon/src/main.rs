mod auth;
mod config;
mod wol;

use std::env;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::TcpListener;
use tracing::{error, info, warn};

use crate::auth::{NonceStore, is_timestamp_valid, verify_signature};
use crate::config::AppConfig;

struct AppState {
    config: AppConfig,
    nonces: NonceStore,
}

#[derive(Deserialize)]
struct WakeRequest {
    target: String,
    timestamp: u64,
    nonce: String,
    signature: String,
}

#[derive(Serialize)]
struct WakeResponse {
    status: &'static str,
    target: String,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: &'static str,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

fn resolve_config_path() -> PathBuf {
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" || arg == "-c" {
            if let Some(val) = args.next() {
                return PathBuf::from(val);
            }
        } else if let Some(val) = arg.strip_prefix("--config=") {
            return PathBuf::from(val);
        }
    }
    if let Ok(val) = env::var("WOL_CONFIG") {
        if !val.is_empty() {
            return PathBuf::from(val);
        }
    }
    PathBuf::from("/etc/wol-daemon/config.toml")
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn wake(
    State(state): State<Arc<AppState>>,
    Json(req): Json<WakeRequest>,
) -> Result<Json<WakeResponse>, (StatusCode, Json<ErrorResponse>)> {
    if !is_timestamp_valid(req.timestamp, state.config.replay_window_secs) {
        warn!(target = %req.target, timestamp = req.timestamp, "rejected expired timestamp");
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse {
                error: "request expired",
            }),
        ));
    }

    if req.nonce.len() < 16 || req.nonce.len() > 128 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "invalid nonce",
            }),
        ));
    }

    if !verify_signature(
        &state.config.authorized_keys,
        req.timestamp,
        &req.nonce,
        &req.target,
        &req.signature,
    ) {
        warn!(target = %req.target, "rejected invalid signature");
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse {
                error: "invalid signature",
            }),
        ));
    }

    match state.nonces.record_if_new(&req.nonce) {
        Ok(true) => {}
        Ok(false) => {
            warn!(target = %req.target, "rejected replayed nonce");
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(ErrorResponse {
                    error: "replayed request",
                }),
            ));
        }
        Err(msg) => {
            warn!("nonce store error: {msg}");
            return Err((
                StatusCode::SERVICE_UNAVAILABLE,
                Json(ErrorResponse { error: msg }),
            ));
        }
    }

    let Some(target) = state.config.targets.get(&req.target) else {
        warn!(target = %req.target, "requested unknown target");
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "unknown target",
            }),
        ));
    };

    if let Err(err) = wol::send_magic_packet(target.mac, target.dest, state.config.wol_bind) {
        error!(target = %req.target, dest = %target.dest, "failed to send magic packet: {err}");
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "failed to send wake packet",
            }),
        ));
    }

    info!(target = %req.target, dest = %target.dest, "sent wake-on-lan packet");
    Ok(Json(WakeResponse {
        status: "sent",
        target: req.target,
    }))
}

fn bind_listener(bind: SocketAddr, bind_interface: Option<&str>) -> io::Result<TcpListener> {
    let domain = if bind.is_ipv4() {
        Domain::IPV4
    } else {
        Domain::IPV6
    };
    let socket = Socket::new(domain, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_reuse_address(true)?;
    #[cfg(any(target_os = "android", target_os = "fuchsia", target_os = "linux"))]
    if let Some(iface) = bind_interface {
        socket.bind_device(Some(iface.as_bytes()))?;
    }
    #[cfg(not(any(target_os = "android", target_os = "fuchsia", target_os = "linux")))]
    if bind_interface.is_some() {
        warn!("bind_interface is only supported on Linux");
    }
    socket.bind(&bind.into())?;
    socket.listen(1024)?;
    socket.set_nonblocking(true)?;
    TcpListener::from_std(socket.into())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config_path = resolve_config_path();
    let config = match AppConfig::load(&config_path) {
        Ok(cfg) => cfg,
        Err(err) => {
            error!("{err}");
            std::process::exit(1);
        }
    };

    if config.authorized_keys.is_empty() {
        warn!("no authorized_keys configured; all wake requests will be rejected");
    }

    let bind = config.bind;
    let bind_interface = config.bind_interface.clone();
    let target_names: Vec<&str> = config.targets.keys().map(String::as_str).collect();
    info!(
        bind = %bind,
        bind_interface = ?bind_interface,
        wol_bind = ?config.wol_bind,
        replay_window_secs = config.replay_window_secs,
        keys = config.authorized_keys.len(),
        targets = ?target_names,
        "starting wol-daemon"
    );

    let state = Arc::new(AppState {
        nonces: NonceStore::new(config.replay_window_secs, config.max_tracked_nonces),
        config,
    });

    let app = Router::new()
        .route("/health", get(health))
        .route("/wake", post(wake))
        .with_state(state);

    let listener = match bind_listener(bind, bind_interface.as_deref()) {
        Ok(l) => l,
        Err(err) => {
            error!("failed to bind {bind}: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        error!("server error: {err}");
        std::process::exit(1);
    }
}
