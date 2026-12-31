use std::sync::Arc;
use std::time::Instant;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::application::use_cases::scrape_page::{ScrapePage, ScrapePageInput, ScrapePageOutput};
use crate::domain::scraping::proxy_pool::{ProxyPoolConfig, RotationStrategy};
use crate::domain::scraping::request::ProxyConfig;
use crate::domain::scraping::workflow::WorkflowStep;
use crate::infrastructure::scraping::ProxyPool;

use super::AppState;
use super::dto::{ErrorResponse, ScrapeRequest, ScrapeResponse};
use super::error::{ApiError, ApiResult, api_error, capacity_refused};

pub async fn scrape(State(state): State<AppState>, Json(mut req): Json<ScrapeRequest>) -> Response {
    if let Err(e) = validate_request(&mut req) {
        return e.into_response();
    }
    let _permit = match state.gate.enter().await {
        Ok(permit) => permit,
        Err(e) => return capacity_refused(&e),
    };
    match run_scrape(&state, req).await {
        Ok(body) => body.into_response(),
        Err(e) => e.into_response(),
    }
}

fn validate_request(req: &mut ScrapeRequest) -> Result<(), ApiError> {
    if req.url.is_empty() || req.url.len() > 4096 {
        return Err(api_error(StatusCode::BAD_REQUEST, "invalid url"));
    }
    if !req.url.starts_with("http://") && !req.url.starts_with("https://") {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "url must use http or https",
        ));
    }
    req.wait_ms = req.wait_ms.min(60_000);
    req.retries = req.retries.min(5);
    Ok(())
}

async fn run_scrape(state: &AppState, req: ScrapeRequest) -> ApiResult<ScrapeResponse> {
    let started = Instant::now();
    let workflow = build_workflow(&req);
    let pool = build_pool(&req);
    let single_proxy = if pool.is_none() {
        req.proxy.clone().map(|url| ProxyConfig { url })
    } else {
        None
    };
    let url = req.url.clone();
    let include_html = req.include_html;
    let input = ScrapePageInput {
        profile: std::path::PathBuf::from(&req.profile),
        binary: state.binary.clone(),
        url: req.url.clone(),
        wait_ms: req.wait_ms,
        screenshot: req.screenshot,
        workflow,
        proxy: single_proxy,
        proxy_pool: pool,
        headful: req.headful,
        wait_for_api: req.wait_for_api.clone(),
        geo_sync: req.geo_sync,
        proxy_guard: req.proxy_guard,
        block_media: req.block_media,
    };
    let uc = ScrapePage::new(Arc::clone(&state.profile_repo), Arc::clone(&state.browsers));
    let (r, attempts) = uc
        .execute_with_retries(&input, req.retries)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("{e:#}"),
                }),
            )
        })?;
    Ok(Json(build_response(
        url,
        include_html,
        &r,
        &started,
        attempts,
    )))
}

fn build_pool(req: &ScrapeRequest) -> Option<Arc<ProxyPool>> {
    if req.proxies.is_empty() {
        return None;
    }

    let proxies: Vec<ProxyConfig> = req
        .proxies
        .iter()
        .map(|u| ProxyConfig { url: u.clone() })
        .collect();

    let strategy = match req.proxy_rotation.as_deref() {
        Some("random") => RotationStrategy::Random,
        _ => RotationStrategy::RoundRobin,
    };

    let config = ProxyPoolConfig {
        strategy,
        cooldown_secs: 60,
        max_failures: 3,
    };

    Some(Arc::new(ProxyPool::new(proxies, config)))
}

fn build_workflow(req: &ScrapeRequest) -> Vec<WorkflowStep> {
    if !req.workflow.is_empty() {
        return req.workflow.clone();
    }
    let mut steps = Vec::new();
    for sel in &req.extract {
        steps.push(WorkflowStep::Extract {
            name: sel.clone(),
            selector: sel.clone(),
            attribute: None,
            limit: 0,
        });
    }
    if let Some(code) = &req.script {
        steps.push(WorkflowStep::Script {
            name: "script".into(),
            code: code.clone(),
            timeout_seconds: 30,
        });
    }
    steps
}

fn build_response(
    url: String,
    include_html: bool,
    result: &ScrapePageOutput,
    started: &Instant,
    attempts: u32,
) -> ScrapeResponse {
    let mut extracted = serde_json::Map::new();
    for (k, v) in &result.page.script_results {
        let parsed: serde_json::Value =
            serde_json::from_str(v).unwrap_or_else(|_| serde_json::Value::String(v.clone()));
        extracted.insert(k.clone(), parsed);
    }

    let screenshot_base64 = if result.page.screenshot.is_empty() {
        None
    } else {
        use base64::Engine as _;
        Some(base64::engine::general_purpose::STANDARD.encode(&result.page.screenshot))
    };

    let html = include_html.then(|| String::from_utf8_lossy(&result.page.html).into_owned());

    ScrapeResponse {
        url,
        final_url: result.page.final_url.clone(),
        http_status: result.page.http_status,
        html_length: result.page.html.len(),
        html,
        user_agent: result.page.user_agent.clone(),
        cookies_count: result.page.cookies.len(),
        blocked: result.blocked,
        extracted: serde_json::Value::Object(extracted),
        screenshot_base64,
        proxy_used: result.proxy_used.clone(),
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        attempts,
    }
}
