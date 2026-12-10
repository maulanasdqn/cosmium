mod control;
mod live;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use thiserror::Error;
use tokio::sync::Mutex;

use crate::domain::scraping::SessionInfo;
use crate::infrastructure::scraping::ChromiumScraper;

pub use control::{NavigationResult, SessionControl};
pub use live::LiveSession;

const REAP_INTERVAL: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy)]
pub struct SessionLimits {
    pub max_sessions: usize,
    pub ttl: Duration,
}

impl Default for SessionLimits {
    fn default() -> Self {
        Self {
            max_sessions: 4,
            ttl: Duration::from_secs(1800),
        }
    }
}

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("{0} browser sessions are open, which is the limit; close one first")]
    Full(usize),
}

pub struct SessionStore {
    limits: SessionLimits,
    live: Mutex<HashMap<String, LiveSession>>,
}

impl SessionStore {
    pub fn start(limits: SessionLimits) -> Arc<Self> {
        let store = Arc::new(Self {
            limits,
            live: Mutex::new(HashMap::new()),
        });
        let weak = Arc::downgrade(&store);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(REAP_INTERVAL).await;
                let Some(store) = weak.upgrade() else {
                    break;
                };
                store.close_expired().await;
            }
        });
        store
    }

    pub const fn limits(&self) -> SessionLimits {
        self.limits
    }

    pub async fn has_room(&self) -> bool {
        self.live.lock().await.len() < self.limits.max_sessions
    }

    pub async fn insert(&self, session: LiveSession) -> Result<SessionInfo, SessionError> {
        let mut live = self.live.lock().await;
        if live.len() >= self.limits.max_sessions {
            drop(live);
            session.close().await;
            return Err(SessionError::Full(self.limits.max_sessions));
        }
        let info = session.info.clone();
        live.insert(info.id.clone(), session);
        drop(live);
        Ok(info)
    }

    pub async fn list(&self) -> Vec<SessionInfo> {
        let mut out: Vec<_> = self
            .live
            .lock()
            .await
            .values()
            .map(|s| s.info.clone())
            .collect();
        out.sort_by_key(|s| s.created_at);
        out
    }

    pub async fn scraper(&self, id: &str) -> Option<Arc<ChromiumScraper>> {
        self.live
            .lock()
            .await
            .get(id)
            .map(LiveSession::shared_scraper)
    }

    pub async fn find(&self, id: &str) -> Option<SessionInfo> {
        self.live.lock().await.get(id).map(|s| s.info.clone())
    }

    pub async fn close(&self, id: &str) -> bool {
        let removed = self.live.lock().await.remove(id);
        let found = removed.is_some();
        if let Some(session) = removed {
            session.close().await;
        }
        found
    }

    pub async fn close_all(&self) {
        let all: Vec<_> = self.live.lock().await.drain().map(|(_, s)| s).collect();
        for session in all {
            session.close().await;
        }
    }

    async fn close_expired(&self) {
        let now = get_unix_now();
        let mut live = self.live.lock().await;
        let ids: Vec<_> = live
            .iter()
            .filter(|(_, s)| s.info.expires_at <= now)
            .map(|(id, _)| id.clone())
            .collect();
        let expired: Vec<_> = ids.iter().filter_map(|id| live.remove(id)).collect();
        drop(live);
        for session in expired {
            tracing::info!(id = session.info.id, "browser session expired");
            session.close().await;
        }
    }
}

pub fn get_unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
