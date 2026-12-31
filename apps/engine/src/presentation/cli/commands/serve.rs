use std::sync::Arc;

use anyhow::Result;
use clap::Args;

use crate::infrastructure::llm::OpenRouterClient;
use crate::infrastructure::llm::openrouter::OpenRouterConfig;
use crate::infrastructure::results::{ResultStore, Retention};
use crate::infrastructure::scraping::{
    BrowserPool, GateLimits, PoolLimits, ScrapeGate, SessionLimits, SessionStore,
};
use crate::presentation::cli::state::CliState;
use crate::presentation::http::AppState;

#[derive(Debug, Args)]
pub struct ServeArgs {
    #[arg(long, default_value = "3000", env = "COSMIUM_PORT")]
    pub port: u16,

    #[arg(long, env = "COSMIUM_BINARY")]
    pub binary: Option<std::path::PathBuf>,

    #[arg(long, default_value = "dev-key", env = "COSMIUM_API_KEY")]
    pub api_key: String,

    #[arg(long, env = "COSMIUM_LLM_API_KEY")]
    pub llm_api_key: Option<String>,

    #[arg(
        long,
        env = "COSMIUM_LLM_BASE_URL",
        default_value = "https://api.deepseek.com"
    )]
    pub llm_base_url: String,

    #[arg(long, env = "COSMIUM_LLM_MODEL", default_value = "deepseek-chat")]
    pub llm_model: String,

    #[arg(long, env = "DEEPSEEK_API_KEY")]
    pub deepseek_api_key: Option<String>,

    #[arg(long, env = "COSMIUM_RESULTS_DIR")]
    pub results_dir: Option<std::path::PathBuf>,

    #[arg(long, default_value_t = 200, env = "COSMIUM_MAX_RESULTS")]
    pub max_results: usize,

    #[arg(long, default_value_t = 30, env = "COSMIUM_MAX_RESULT_AGE_DAYS")]
    pub max_result_age_days: u64,

    #[arg(long, default_value_t = 4, env = "COSMIUM_MAX_BROWSERS", value_parser = clap::value_parser!(u16).range(1..))]
    pub max_browsers: u16,

    #[arg(long, default_value_t = 50, env = "COSMIUM_BROWSER_MAX_PAGES", value_parser = clap::value_parser!(u32).range(1..))]
    pub browser_max_pages: u32,

    #[arg(long, default_value_t = 1800, env = "COSMIUM_BROWSER_MAX_AGE_SECS")]
    pub browser_max_age_secs: u64,

    #[arg(long, default_value_t = 300, env = "COSMIUM_BROWSER_IDLE_SECS")]
    pub browser_idle_secs: u64,

    #[arg(long, default_value_t = 4, env = "COSMIUM_MAX_SESSIONS", value_parser = clap::value_parser!(u16).range(1..))]
    pub max_sessions: u16,

    #[arg(long, default_value_t = 1800, env = "COSMIUM_SESSION_TTL_SECS")]
    pub session_ttl_secs: u64,

    #[arg(long, default_value_t = 4, env = "COSMIUM_MAX_SCRAPES", value_parser = clap::value_parser!(u16).range(1..))]
    pub max_scrapes: u16,

    #[arg(long, default_value_t = 30, env = "COSMIUM_SCRAPE_QUEUE_SECS")]
    pub scrape_queue_secs: u64,

    #[arg(long, default_value_t = 85, env = "COSMIUM_MAX_MEMORY_PERCENT", value_parser = clap::value_parser!(u8).range(0..=100))]
    pub max_memory_percent: u8,
}

impl ServeArgs {
    const fn pool_limits(&self) -> PoolLimits {
        PoolLimits {
            max_browsers: self.max_browsers as usize,
            max_pages: self.browser_max_pages,
            max_age: std::time::Duration::from_secs(self.browser_max_age_secs),
            idle_ttl: std::time::Duration::from_secs(self.browser_idle_secs),
        }
    }

    const fn gate_limits(&self) -> GateLimits {
        GateLimits {
            max_scrapes: self.max_scrapes as usize,
            queue_wait: std::time::Duration::from_secs(self.scrape_queue_secs),
            max_memory_percent: self.max_memory_percent,
        }
    }

    const fn session_limits(&self) -> SessionLimits {
        SessionLimits {
            max_sessions: self.max_sessions as usize,
            ttl: std::time::Duration::from_secs(self.session_ttl_secs),
        }
    }
}

fn build_llm(
    key: Option<String>,
    base_url: &str,
) -> Option<Arc<dyn crate::domain::llm::LlmClient>> {
    let key = key.filter(|k| !k.trim().is_empty())?;
    let client = OpenRouterClient::new(OpenRouterConfig {
        api_key: key,
        base_url: base_url.trim_end_matches('/').to_owned(),
        referer: None,
        title: None,
    });
    Some(Arc::new(client))
}

fn host_of(url: &str) -> &str {
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or(url)
}

pub async fn execute(args: ServeArgs, state: &CliState) -> Result<()> {
    let browsers = BrowserPool::start(args.pool_limits());
    let sessions = SessionStore::start(args.session_limits());
    let gate = Arc::new(ScrapeGate::new(args.gate_limits()));
    let binary = args.binary.unwrap_or_else(|| state.binary.clone());

    let llm = build_llm(
        args.llm_api_key.or(args.deepseek_api_key),
        &args.llm_base_url,
    );
    let llm_host = host_of(&args.llm_base_url);

    let env = config::env::Env::init()?;

    let app_state = AppState {
        profile_repo: Arc::clone(&state.profile_repo),
        binary,
        profiles_dir: env.profiles_dir.clone(),
        api_key: args.api_key,
        llm,
        llm_model: args.llm_model.clone(),
        results: Arc::new(ResultStore::new(
            args.results_dir.unwrap_or_else(ResultStore::default_dir),
            Retention {
                max_results: args.max_results,
                max_age_days: args.max_result_age_days,
            },
        )),
        browsers,
        sessions,
        gate,
    };

    println!(
        "  Cosmium server starting on http://localhost:{}",
        args.port
    );
    if app_state.llm.is_some() {
        println!("  AI features: enabled ({} via {llm_host})", args.llm_model);
    }
    println!("  Open your browser to start scraping\n");

    crate::presentation::http::serve(app_state, args.port).await
}
