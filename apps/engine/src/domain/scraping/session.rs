use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionInfo {
    pub id: String,
    pub profile: String,
    pub cdp_url: String,
    pub is_proxied: bool,
    pub created_at: u64,
    pub expires_at: u64,
}
