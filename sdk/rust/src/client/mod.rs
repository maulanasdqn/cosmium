mod path;

use std::time::Duration;

use reqwest::{Method, RequestBuilder};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::ClientError;
use crate::scrape::{ScrapeBody, ScrapeOptions, ScrapeResult};
use crate::session::{Session, SessionBody, SessionList, SessionOptions};

const DEFAULT_URL: &str = "http://localhost:3000";
const DEFAULT_API_KEY: &str = "dev-key";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Health {
    pub status: String,
    pub version: String,
    pub binary_found: bool,
    pub llm_configured: bool,
}

#[derive(Debug, Deserialize)]
struct ProfileList {
    profiles: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    base_url: String,
    api_key: String,
}

impl Client {
    pub fn new(base_url: &str, api_key: &str) -> Result<Self, ClientError> {
        Self::with_timeout(base_url, api_key, DEFAULT_TIMEOUT)
    }

    pub fn from_env() -> Result<Self, ClientError> {
        let base_url = std::env::var("COSMIUM_URL").unwrap_or_else(|_| DEFAULT_URL.to_owned());
        let api_key =
            std::env::var("COSMIUM_API_KEY").unwrap_or_else(|_| DEFAULT_API_KEY.to_owned());
        Self::new(&base_url, &api_key)
    }

    pub fn with_timeout(
        base_url: &str,
        api_key: &str,
        timeout: Duration,
    ) -> Result<Self, ClientError> {
        let http = reqwest::Client::builder().timeout(timeout).build()?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            api_key: api_key.to_owned(),
        })
    }

    pub async fn fetch_health(&self) -> Result<Health, ClientError> {
        send(self.build_request(Method::GET, "/health")).await
    }

    pub async fn fetch_profiles(&self) -> Result<Vec<String>, ClientError> {
        let list: ProfileList = send(self.build_request(Method::GET, "/v1/profiles")).await?;
        Ok(list.profiles)
    }

    pub async fn scrape(
        &self,
        url: &str,
        profile: &str,
        options: &ScrapeOptions,
    ) -> Result<ScrapeResult, ClientError> {
        let body = ScrapeBody {
            url,
            profile,
            options,
        };
        send(self.build_request(Method::POST, "/v1/scrape").json(&body)).await
    }

    pub async fn create_session(
        &self,
        profile: &str,
        options: &SessionOptions,
    ) -> Result<Session, ClientError> {
        let body = SessionBody { profile, options };
        send(self.build_request(Method::POST, "/v1/sessions").json(&body)).await
    }

    pub async fn fetch_sessions(&self) -> Result<Vec<Session>, ClientError> {
        let list: SessionList = send(self.build_request(Method::GET, "/v1/sessions")).await?;
        Ok(list.sessions)
    }

    pub async fn delete_session(&self, id: &str) -> Result<(), ClientError> {
        let route = format!("/v1/sessions/{}", path::build_segment(id));
        let _: Value = send(self.build_request(Method::DELETE, &route)).await?;
        Ok(())
    }

    fn build_request(&self, method: Method, route: &str) -> RequestBuilder {
        self.http
            .request(method, format!("{}/api{route}", self.base_url))
            .header("x-api-key", &self.api_key)
    }
}

async fn send<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, ClientError> {
    let response = request.send().await?;
    let status = response.status();
    let text = response.text().await?;
    if !status.is_success() {
        return Err(ClientError::Server {
            status: status.as_u16(),
            message: get_error_message(&text),
        });
    }
    Ok(serde_json::from_str(&text)?)
}

fn get_error_message(text: &str) -> String {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|value| {
            value
                .get("error")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| text.to_owned())
}
