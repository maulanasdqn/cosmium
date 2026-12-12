use serde::{Deserialize, Serialize};

use crate::proxy::ProxyGuard;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SessionOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    pub headful: bool,
    pub geo_sync: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_guard: Option<ProxyGuard>,
}

#[derive(Debug, Serialize)]
pub(crate) struct SessionBody<'a> {
    pub(crate) profile: &'a str,
    #[serde(flatten)]
    pub(crate) options: &'a SessionOptions,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Session {
    pub id: String,
    pub profile: String,
    pub cdp_url: String,
    pub is_proxied: bool,
    pub created_at: u64,
    pub expires_at: u64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SessionList {
    pub(crate) sessions: Vec<Session>,
}
