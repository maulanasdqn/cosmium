use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chromiumoxide::cdp::browser_protocol::target::EventTargetCreated;
use futures_util::StreamExt;

use crate::domain::scraping::SessionInfo;
use crate::domain::scraping::port::BrowserSession;
use crate::infrastructure::scraping::{ChromiumScraper, ProxyForwarder};

const ATTACH_RETRIES: u32 = 40;
const ATTACH_DELAY: Duration = Duration::from_millis(25);

pub struct LiveSession {
    pub info: SessionInfo,
    scraper: Arc<ChromiumScraper>,
    session: Arc<dyn BrowserSession>,
    _forwarder: Option<ProxyForwarder>,
    watcher: tokio::task::JoinHandle<()>,
    data_dir: PathBuf,
}

impl LiveSession {
    pub fn new(
        info: SessionInfo,
        scraper: ChromiumScraper,
        session: Arc<dyn BrowserSession>,
        forwarder: Option<ProxyForwarder>,
        data_dir: PathBuf,
    ) -> Self {
        let scraper = Arc::new(scraper);
        let watcher = tokio::spawn(watch_pages(Arc::clone(&scraper)));
        Self {
            info,
            scraper,
            session,
            _forwarder: forwarder,
            watcher,
            data_dir,
        }
    }

    pub fn shared_scraper(&self) -> Arc<ChromiumScraper> {
        Arc::clone(&self.scraper)
    }

    pub async fn close(self) {
        self.watcher.abort();
        let _ = self.watcher.await;
        match Arc::try_unwrap(self.scraper) {
            Ok(scraper) => scraper.close().await,
            Err(shared) => shared.request_close().await,
        }
        if let Err(e) = self.session.shutdown().await {
            tracing::debug!(error = %e, "session shutdown failed");
        }
        if let Err(e) = tokio::fs::remove_dir_all(&self.data_dir).await {
            tracing::debug!(error = %e, "removing the session data dir failed");
        }
        tracing::info!(id = self.info.id, "closed browser session");
    }
}

async fn watch_pages(scraper: Arc<ChromiumScraper>) {
    if let Ok(pages) = scraper.browser.pages().await {
        for page in pages {
            scraper.prepare_page(&page).await;
        }
    }
    let Ok(mut events) = scraper.browser.event_listener::<EventTargetCreated>().await else {
        tracing::warn!("listening for new pages failed; new pages get no stealth setup");
        return;
    };
    while let Some(event) = events.next().await {
        if event.target_info.r#type != "page" {
            continue;
        }
        let target = event.target_info.target_id.clone();
        for _ in 0..ATTACH_RETRIES {
            if let Ok(page) = scraper.browser.get_page(target.clone()).await {
                scraper.prepare_page(&page).await;
                break;
            }
            tokio::time::sleep(ATTACH_DELAY).await;
        }
    }
}
