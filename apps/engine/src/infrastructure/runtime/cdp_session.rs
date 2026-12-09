use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::handler::Handler;
use futures_util::StreamExt;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::domain::runtime::browser::LaunchSpec;
use crate::domain::runtime::error::{RuntimeError, RuntimeResult};
use crate::domain::scraping::port::{BrowserSession, CdpEndpoint};

const HANDLER_ERROR_WINDOW: Duration = Duration::from_secs(1);
const HANDLER_ERROR_BURST: u32 = 16;

pub struct CdpSessionRuntime {
    state: Arc<Mutex<Option<SessionState>>>,
}

struct SessionState {
    _handler: JoinHandle<()>,
}

impl CdpSessionRuntime {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(None)),
        }
    }
}

impl Default for CdpSessionRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BrowserSession for CdpSessionRuntime {
    async fn launch_with_cdp(&self, binary: &Path, spec: LaunchSpec) -> RuntimeResult<CdpEndpoint> {
        if !binary.exists() {
            return Err(RuntimeError::BinaryNotFound(binary.to_path_buf()));
        }

        let mut builder = BrowserConfig::builder()
            .disable_default_args()
            .viewport(None)
            .chrome_executable(binary);

        if let Some(dir) = spec.user_data_dir.as_ref() {
            std::fs::create_dir_all(dir).map_err(|source| RuntimeError::Spawn {
                binary: binary.to_path_buf(),
                source,
            })?;
            builder = builder.user_data_dir(dir);
        }

        for (k, v) in &spec.env {
            builder = builder.env(k, v);
        }
        if let Some((k, v)) = super::fonts::fontconfig_env(spec.fontconfig.as_ref()) {
            builder = builder.env(k, v);
        }

        let cosmium_count = spec.flags.iter().filter(|f| f.contains("cosmium-")).count();
        tracing::debug!(
            total = spec.flags.len(),
            cosmium = cosmium_count,
            "forwarding flags to browser"
        );
        for flag in &spec.flags {
            let stripped = flag.strip_prefix("--").unwrap_or(flag);
            builder = builder.arg(stripped);
        }

        let config = builder.build().map_err(|e| RuntimeError::Spawn {
            binary: binary.to_path_buf(),
            source: std::io::Error::other(e),
        })?;

        let (browser, handler) =
            Browser::launch(config)
                .await
                .map_err(|e| RuntimeError::Spawn {
                    binary: binary.to_path_buf(),
                    source: std::io::Error::other(e.to_string()),
                })?;

        let handler_task = tokio::spawn(pump(handler));

        *self.state.lock().await = Some(SessionState {
            _handler: handler_task,
        });

        Ok(CdpEndpoint { browser })
    }

    async fn shutdown(&self) -> RuntimeResult<()> {
        let state = self.state.lock().await.take();
        drop(state);
        Ok(())
    }
}

async fn pump(mut handler: Handler) {
    let mut window_start = Instant::now();
    let mut burst = 0_u32;
    while let Some(event) = handler.next().await {
        let Err(e) = event else {
            continue;
        };
        if window_start.elapsed() > HANDLER_ERROR_WINDOW {
            window_start = Instant::now();
            burst = 0;
        }
        burst = burst.saturating_add(1);
        tracing::warn!(error = %e, burst, "CDP handler error");
        if burst >= HANDLER_ERROR_BURST {
            tracing::error!("CDP connection keeps failing, dropping it");
            break;
        }
    }
}
