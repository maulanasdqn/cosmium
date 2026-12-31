use serde::{Deserialize, Serialize};

use super::workflow::WorkflowStep;

#[derive(Debug, Clone)]
pub struct ScrapeRequest {
    pub url: String,
    pub wait_ms: u32,
    pub screenshot: bool,
    pub workflow: Vec<WorkflowStep>,
    pub proxy: Option<ProxyConfig>,
    pub wait_for_api: Option<String>,
    pub block_media: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyConfig {
    pub url: String,
}

const WIREGUARD_SCHEME: &str = "wireguard://";

impl ProxyConfig {
    pub fn is_wireguard(&self) -> bool {
        is_wireguard_url(&self.url)
    }
}

pub fn is_wireguard_url(url: &str) -> bool {
    url.get(..WIREGUARD_SCHEME.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(WIREGUARD_SCHEME))
}
