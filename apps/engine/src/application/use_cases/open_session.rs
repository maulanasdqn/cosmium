use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use rand::Rng;

use crate::application::use_cases::browser_launch::{LaunchOptions, start_browser};
use crate::domain::profile::ProfileRepository;
use crate::domain::runtime::user_data_dir_for;
use crate::domain::scraping::request::ProxyConfig;
use crate::domain::scraping::{ProxyGuard, SessionInfo};
use crate::infrastructure::scraping::sessions::get_unix_now;
use crate::infrastructure::scraping::{LiveSession, SessionError, SessionStore};

pub struct OpenSessionInput {
    pub profile: PathBuf,
    pub binary: PathBuf,
    pub proxy: Option<ProxyConfig>,
    pub headful: bool,
    pub geo_sync: bool,
    pub proxy_guard: ProxyGuard,
}

pub struct OpenSession {
    profile_repo: Arc<dyn ProfileRepository>,
    sessions: Arc<SessionStore>,
}

impl OpenSession {
    pub fn new(profile_repo: Arc<dyn ProfileRepository>, sessions: Arc<SessionStore>) -> Self {
        Self {
            profile_repo,
            sessions,
        }
    }

    pub async fn execute(&self, input: OpenSessionInput) -> Result<SessionInfo> {
        if !self.sessions.has_room().await {
            return Err(SessionError::Full(self.sessions.limits().max_sessions).into());
        }
        let profile = self
            .profile_repo
            .load(&input.profile)
            .await
            .with_context(|| format!("loading {}", input.profile.display()))?;
        let id = build_session_id();
        let proxy_url = input.proxy.as_ref().map(|p| p.url.as_str());
        let base = user_data_dir_for(&profile.name, proxy_url);
        let data_dir = PathBuf::from(format!("{}-session-{id}", base.display()));
        let opts = LaunchOptions {
            binary: input.binary,
            headful: input.headful,
            geo_sync: input.geo_sync,
            proxy_guard: input.proxy_guard,
            data_dir: Some(data_dir.clone()),
        };
        let started = start_browser(&opts, profile, input.proxy.as_ref()).await?;
        let now = get_unix_now();
        let info = SessionInfo {
            id,
            profile: started.profile.name.clone(),
            cdp_url: started.scraper.browser.websocket_address().clone(),
            is_proxied: input.proxy.is_some(),
            created_at: now,
            expires_at: now + self.sessions.limits().ttl.as_secs(),
        };
        let live = LiveSession::new(
            info,
            started.scraper,
            started.session,
            started.forwarder,
            data_dir,
        );
        let info = self.sessions.insert(live).await?;
        tracing::info!(
            id = info.id,
            profile = info.profile,
            "opened browser session"
        );
        Ok(info)
    }
}

fn build_session_id() -> String {
    let bytes: [u8; 8] = rand::rng().random();
    bytes.iter().fold(String::with_capacity(16), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

#[cfg(test)]
mod tests {
    use super::build_session_id;

    #[test]
    fn session_id_is_16_hex_chars() {
        let id = build_session_id();
        assert_eq!(id.len(), 16);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(id, build_session_id());
    }
}
