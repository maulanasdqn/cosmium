use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use crate::domain::scraping::{ExitInfo, ProxyConfig, is_wireguard_url};
use crate::infrastructure::scraping::proxy::ProxyForwarder;

const LOOKUP_TIMEOUT: Duration = Duration::from_secs(6);

static CACHE: LazyLock<Mutex<HashMap<String, ExitInfo>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub async fn exit_timezone(proxy: Option<&str>) -> Option<String> {
    let exit = fetch_exit(proxy).await?;
    tracing::info!(tz = exit.timezone, "geo-synced timezone from exit IP");
    Some(exit.timezone)
}

pub async fn fetch_exit(proxy: Option<&str>) -> Option<ExitInfo> {
    let key = proxy.unwrap_or_default().to_owned();
    let cached = CACHE.lock().await.get(&key).cloned();
    if cached.is_some() {
        return cached;
    }
    let forwarder = match proxy {
        Some(url) if is_wireguard_url(url) => Some(
            ProxyForwarder::start(&ProxyConfig {
                url: url.to_owned(),
            })
            .await?,
        ),
        Some(_) | None => None,
    };
    let local_proxy = forwarder.as_ref().map(ProxyForwarder::get_proxy_url);
    let client = client(local_proxy.as_deref().or(proxy))?;
    let started = Instant::now();
    let mut exit = match ipwho(&client).await {
        Some(exit) => exit,
        None => ip_api(&client).await?,
    };
    exit.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    if !is_valid_tz(&exit.timezone) {
        tracing::warn!(
            tz = exit.timezone,
            "geo lookup returned an invalid timezone"
        );
        return None;
    }
    CACHE.lock().await.insert(key, exit.clone());
    Some(exit)
}

fn client(proxy: Option<&str>) -> Option<reqwest::Client> {
    let mut builder = reqwest::Client::builder().timeout(LOOKUP_TIMEOUT);
    if let Some(url) = proxy {
        builder = builder.proxy(reqwest::Proxy::all(url).ok()?);
    }
    builder.build().ok()
}

async fn fetch_json(client: &reqwest::Client, url: &str) -> Option<serde_json::Value> {
    client.get(url).send().await.ok()?.json().await.ok()
}

fn get_str(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(ToOwned::to_owned)
}

async fn ipwho(client: &reqwest::Client) -> Option<ExitInfo> {
    let v = fetch_json(client, "https://ipwho.is/").await?;
    Some(ExitInfo {
        ip: get_str(&v, "ip")?,
        country_code: get_str(&v, "country_code")?,
        timezone: get_str(v.get("timezone")?, "id")?,
        latency_ms: 0,
    })
}

async fn ip_api(client: &reqwest::Client) -> Option<ExitInfo> {
    let v = fetch_json(
        client,
        "http://ip-api.com/json/?fields=status,query,countryCode,timezone",
    )
    .await?;
    Some(ExitInfo {
        ip: get_str(&v, "query")?,
        country_code: get_str(&v, "countryCode")?,
        timezone: get_str(&v, "timezone")?,
        latency_ms: 0,
    })
}

fn is_valid_tz(tz: &str) -> bool {
    !tz.is_empty()
        && tz.len() < 64
        && tz
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '+'))
}

#[cfg(test)]
mod tests {
    use super::is_valid_tz;

    #[test]
    fn accepts_iana_names_and_rejects_injection() {
        assert!(is_valid_tz("Asia/Jakarta"));
        assert!(is_valid_tz("America/Argentina/Buenos_Aires"));
        assert!(is_valid_tz("Etc/GMT+7"));
        assert!(!is_valid_tz("Asia/Jakarta --no-sandbox"));
        assert!(!is_valid_tz(""));
    }
}
