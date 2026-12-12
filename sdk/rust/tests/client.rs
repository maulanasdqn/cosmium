use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use cosmium_client::{Client, ClientError, ProxyGuard, ProxyPolicy, ScrapeOptions, SessionOptions};
use serde_json::{Value, json};

const KEY: &str = "test-key";

fn build_session(profile: &str, is_proxied: bool) -> Value {
    json!({
        "id": "38a4cc03",
        "profile": profile,
        "cdp_url": "ws://127.0.0.1:9222/devtools/browser/x",
        "is_proxied": is_proxied,
        "created_at": 10,
        "expires_at": 20,
    })
}

async fn health(headers: HeaderMap) -> (StatusCode, Json<Value>) {
    if headers.get("x-api-key").and_then(|v| v.to_str().ok()) != Some(KEY) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "invalid api key"})),
        );
    }
    let body =
        json!({"status": "ok", "version": "0.7.4", "binary_found": true, "llm_configured": false});
    (StatusCode::OK, Json(body))
}

async fn scrape(Json(body): Json<Value>) -> Json<Value> {
    let url = body.get("url").cloned().unwrap_or_default();
    Json(json!({
        "url": url,
        "final_url": url,
        "http_status": 200,
        "html_length": 5,
        "user_agent": "ua",
        "cookies_count": 0,
        "blocked": false,
        "extracted": body,
        "elapsed_ms": 7,
        "attempts": 1,
    }))
}

async fn open_session(Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    let profile = body
        .get("profile")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if profile == "missing" {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"error": "profile not found"})),
        );
    }
    let session = build_session(profile, body.get("proxy").is_some());
    (StatusCode::OK, Json(session))
}

async fn spawn_server() -> std::io::Result<String> {
    let app = Router::new()
        .route("/api/health", get(health))
        .route(
            "/api/v1/profiles",
            get(|| async { Json(json!({"profiles": ["a", "b"]})) }),
        )
        .route("/api/v1/scrape", post(scrape))
        .route(
            "/api/v1/sessions",
            post(open_session)
                .get(|| async { Json(json!({"sessions": [build_session("a", false)]})) }),
        )
        .route(
            "/api/v1/sessions/{id}",
            delete(|Path(id): Path<String>| async move { Json(json!({"deleted": id})) }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, app).await });
    Ok(format!("http://{addr}/"))
}

#[tokio::test]
async fn fetch_health_sends_the_api_key() {
    let url = spawn_server().await.unwrap();
    let health = Client::new(&url, KEY)
        .unwrap()
        .fetch_health()
        .await
        .unwrap();
    assert_eq!(health.status, "ok");
    assert!(health.binary_found);
}

#[tokio::test]
async fn server_error_gives_status_and_message() {
    let url = spawn_server().await.unwrap();
    let err = Client::new(&url, "wrong")
        .unwrap()
        .fetch_health()
        .await
        .unwrap_err();
    let ClientError::Server { status, message } = err else {
        panic!("unexpected error: {err}");
    };
    assert_eq!(status, 401);
    assert_eq!(message, "invalid api key");
}

#[tokio::test]
async fn fetch_profiles_returns_names() {
    let url = spawn_server().await.unwrap();
    let profiles = Client::new(&url, KEY)
        .unwrap()
        .fetch_profiles()
        .await
        .unwrap();
    assert_eq!(profiles, ["a", "b"]);
}

#[tokio::test]
async fn scrape_sends_only_the_set_options() {
    let url = spawn_server().await.unwrap();
    let mut options = ScrapeOptions {
        wait_ms: Some(1500),
        extract: vec!["h1".to_owned()],
        proxy_guard: Some(ProxyGuard {
            policy: ProxyPolicy::Block,
            is_proxy_required: true,
        }),
        ..ScrapeOptions::default()
    };
    options.extra.insert("workflow".to_owned(), json!([]));
    let client = Client::new(&url, KEY).unwrap();
    let result = client
        .scrape("https://example.com", "a", &options)
        .await
        .unwrap();
    assert_eq!(result.http_status, 200);
    assert_eq!(
        result.extracted,
        json!({
            "url": "https://example.com",
            "profile": "a",
            "wait_ms": 1500,
            "extract": ["h1"],
            "proxy_guard": {"policy": "block", "is_proxy_required": true},
            "workflow": [],
        })
    );
}

#[tokio::test]
async fn sessions_can_be_created_listed_and_deleted() {
    let url = spawn_server().await.unwrap();
    let client = Client::new(&url, KEY).unwrap();
    let options = SessionOptions {
        proxy: Some("socks5://h:1080".to_owned()),
        ..SessionOptions::default()
    };
    let session = client.create_session("a", &options).await.unwrap();
    assert!(session.is_proxied);
    assert!(session.cdp_url.starts_with("ws://"));
    assert_eq!(client.fetch_sessions().await.unwrap().len(), 1);
    client.delete_session("a b").await.unwrap();
}

#[tokio::test]
async fn create_session_reports_a_missing_profile() {
    let url = spawn_server().await.unwrap();
    let client = Client::new(&url, KEY).unwrap();
    let err = client
        .create_session("missing", &SessionOptions::default())
        .await
        .unwrap_err();
    assert!(matches!(err, ClientError::Server { status: 404, .. }));
}
