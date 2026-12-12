# cosmium-client (Rust)

An async Rust client for a Cosmium server (`cosmium serve`). It uses `reqwest` with rustls and needs a Tokio runtime.

```toml
[dependencies]
cosmium-client = "0.7"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

`Client::from_env()` reads `COSMIUM_URL` (default `http://localhost:3000`) and `COSMIUM_API_KEY` (default `dev-key`). `Client::new(url, key)` and `Client::with_timeout(url, key, timeout)` take the values directly. The default timeout is 120 seconds.

## Scrape a page

```rust
use cosmium_client::{Client, ProxyGuard, ProxyPolicy, ScrapeOptions};

#[tokio::main]
async fn main() -> Result<(), cosmium_client::ClientError> {
    let client = Client::from_env()?;
    let options = ScrapeOptions {
        proxy: Some("socks5://user:pass@host:1080".to_owned()),
        proxy_guard: Some(ProxyGuard { policy: ProxyPolicy::Block, is_proxy_required: true }),
        wait_ms: Some(1500),
        extract: vec!["h1".to_owned()],
        ..ScrapeOptions::default()
    };
    let result = client.scrape("https://example.com", "win11_rtx3060_en-us", &options).await?;
    println!("{} {} {}", result.http_status, result.blocked, result.extracted);
    Ok(())
}
```

Put other fields of `POST /api/v1/scrape`, for example `workflow` or `proxies`, in `options.extra`.

## Drive a browser over CDP

`create_session` starts a browser with a profile and returns its CDP endpoint. Connect any CDP client to `cdp_url`, for example `chromiumoxide`.

```rust
use cosmium_client::{Client, ClientError, SessionOptions};

async fn run() -> Result<(), ClientError> {
    let client = Client::from_env()?;
    let session = client.create_session("win11_rtx3060_en-us", &SessionOptions::default()).await?;
    println!("{}", session.cdp_url);
    client.delete_session(&session.id).await?;
    Ok(())
}
```

## Functions

| Function | Route |
|---|---|
| `fetch_health` | `GET /api/health` |
| `fetch_profiles` | `GET /api/v1/profiles` |
| `scrape` | `POST /api/v1/scrape` |
| `create_session` | `POST /api/v1/sessions` |
| `fetch_sessions` | `GET /api/v1/sessions` |
| `delete_session` | `DELETE /api/v1/sessions/{id}` |

A response with an error status gives `ClientError::Server` with the status and the server message.
