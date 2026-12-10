use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow};
use chromiumoxide::Page;
use serde::Serialize;
use tokio::sync::Mutex;

use super::SessionStore;
use crate::infrastructure::scraping::ChromiumScraper;
use crate::infrastructure::scraping::behavior::{Point, element_box, keyboard, mouse};
use crate::infrastructure::scraping::chromium_scraper::capture_screenshot;

const VIEWPORT: (f64, f64) = (1280.0, 720.0);
const TEXT_JS: &str = "document.body ? document.body.innerText : ''";

#[derive(Clone)]
struct PageState {
    page: Page,
    cursor: Arc<Mutex<Point>>,
}

#[derive(Debug, Serialize)]
pub struct NavigationResult {
    pub url: String,
    pub title: String,
}

pub struct SessionControl {
    store: Arc<SessionStore>,
    pages: Mutex<HashMap<String, PageState>>,
}

impl SessionControl {
    pub fn new(store: Arc<SessionStore>) -> Self {
        Self {
            store,
            pages: Mutex::new(HashMap::new()),
        }
    }

    pub const fn store(&self) -> &Arc<SessionStore> {
        &self.store
    }

    pub async fn close(&self, id: &str) -> bool {
        self.pages.lock().await.remove(id);
        self.store.close(id).await
    }

    async fn page(&self, id: &str) -> Result<PageState> {
        let known = self.pages.lock().await.get(id).cloned();
        if let Some(state) = known {
            return Ok(state);
        }
        let scraper: Arc<ChromiumScraper> = self
            .store
            .scraper(id)
            .await
            .ok_or_else(|| anyhow!("browser session {id} is not open; open a browser first"))?;
        let page = scraper
            .new_stealth_page()
            .await
            .context("opening a page in the session failed")?;
        let state = PageState {
            page,
            cursor: Arc::new(Mutex::new(mouse::initial_cursor(VIEWPORT.0, VIEWPORT.1))),
        };
        self.pages.lock().await.insert(id.to_owned(), state.clone());
        Ok(state)
    }

    pub async fn navigate(&self, id: &str, url: &str, wait_ms: u64) -> Result<NavigationResult> {
        let state = self.page(id).await?;
        ChromiumScraper::navigate_tolerant(&state.page, url, wait_ms).await;
        Ok(NavigationResult {
            url: state.page.url().await.ok().flatten().unwrap_or_default(),
            title: state
                .page
                .get_title()
                .await
                .ok()
                .flatten()
                .unwrap_or_default(),
        })
    }

    pub async fn text(&self, id: &str, max_chars: usize) -> Result<String> {
        let state = self.page(id).await?;
        let text: String = state
            .page
            .evaluate(TEXT_JS)
            .await
            .context("reading the page text failed")?
            .into_value()
            .unwrap_or_default();
        Ok(text.chars().take(max_chars).collect())
    }

    pub async fn screenshot(&self, id: &str) -> Result<Vec<u8>> {
        let state = self.page(id).await?;
        let bytes = capture_screenshot(&state.page).await;
        if bytes.is_empty() {
            return Err(anyhow!("the screenshot failed"));
        }
        Ok(bytes)
    }

    pub async fn click(&self, id: &str, selector: &str) -> Result<()> {
        let state = self.page(id).await?;
        if element_box(&state.page, selector).await.is_none() {
            return Err(anyhow!(
                "no visible element matches the selector {selector}"
            ));
        }
        let mut cursor = *state.cursor.lock().await;
        mouse::click(&state.page, selector, &mut cursor).await;
        *state.cursor.lock().await = cursor;
        Ok(())
    }

    pub async fn type_text(&self, id: &str, selector: &str, text: &str) -> Result<()> {
        self.click(id, selector).await?;
        let state = self.page(id).await?;
        keyboard::type_text(&state.page, text).await;
        Ok(())
    }

    pub async fn evaluate(&self, id: &str, expression: &str) -> Result<serde_json::Value> {
        let state = self.page(id).await?;
        let result = state
            .page
            .evaluate(expression)
            .await
            .context("the script failed in the page")?;
        Ok(result.into_value().unwrap_or(serde_json::Value::Null))
    }
}
