use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::proxy::ProxyGuard;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ScrapeOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_guard: Option<ProxyGuard>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait_ms: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screenshot: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headful: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extract: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_html: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait_for_api: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retries: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geo_sync: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ScrapeBody<'a> {
    pub(crate) url: &'a str,
    pub(crate) profile: &'a str,
    #[serde(flatten)]
    pub(crate) options: &'a ScrapeOptions,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ScrapeResult {
    pub url: String,
    pub final_url: String,
    pub http_status: i32,
    pub html_length: usize,
    #[serde(default)]
    pub html: Option<String>,
    pub user_agent: String,
    pub cookies_count: usize,
    pub blocked: bool,
    pub extracted: Value,
    #[serde(default)]
    pub screenshot_base64: Option<String>,
    #[serde(default)]
    pub proxy_used: Option<String>,
    pub elapsed_ms: u64,
    pub attempts: u32,
}
