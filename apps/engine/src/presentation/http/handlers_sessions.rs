use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::application::use_cases::open_session::{OpenSession, OpenSessionInput};
use crate::domain::profile::ProfileError;
use crate::domain::scraping::request::ProxyConfig;
use crate::domain::scraping::{ProxyGuard, SessionInfo};
use crate::infrastructure::scraping::SessionError;

use super::AppState;
use super::dto_platform::DeletedResponse;
use super::error::{ApiResult, api_error, internal_chain, profile_load_failed};

#[derive(Debug, Deserialize)]
pub struct OpenSessionRequest {
    pub profile: String,
    pub proxy: Option<String>,
    #[serde(default)]
    pub headful: bool,
    #[serde(default)]
    pub geo_sync: bool,
    #[serde(default)]
    pub proxy_guard: ProxyGuard,
}

#[derive(Debug, Serialize)]
pub struct SessionsResponse {
    pub sessions: Vec<SessionInfo>,
}

pub async fn open(
    State(state): State<AppState>,
    Json(req): Json<OpenSessionRequest>,
) -> ApiResult<SessionInfo> {
    let uc = OpenSession::new(Arc::clone(&state.profile_repo), Arc::clone(&state.sessions));
    let input = OpenSessionInput {
        profile: PathBuf::from(&req.profile),
        binary: state.binary.clone(),
        proxy: req.proxy.map(|url| ProxyConfig { url }),
        headful: req.headful,
        geo_sync: req.geo_sync,
        proxy_guard: req.proxy_guard,
    };
    let info = uc.execute(input).await.map_err(|e| {
        if e.downcast_ref::<SessionError>().is_some() {
            api_error(StatusCode::TOO_MANY_REQUESTS, e.to_string())
        } else if let Some(pe) = e.downcast_ref::<ProfileError>() {
            profile_load_failed(&req.profile, pe)
        } else {
            internal_chain(&e)
        }
    })?;
    Ok(Json(info))
}

pub async fn list(State(state): State<AppState>) -> ApiResult<SessionsResponse> {
    Ok(Json(SessionsResponse {
        sessions: state.sessions.list().await,
    }))
}

pub async fn get(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<SessionInfo> {
    state.sessions.find(&id).await.map(Json).ok_or_else(|| {
        api_error(
            StatusCode::NOT_FOUND,
            format!("browser session {id} not found"),
        )
    })
}

pub async fn close(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<DeletedResponse> {
    if state.sessions.close(&id).await {
        Ok(Json(DeletedResponse { deleted: id }))
    } else {
        Err(api_error(
            StatusCode::NOT_FOUND,
            format!("browser session {id} not found"),
        ))
    }
}
