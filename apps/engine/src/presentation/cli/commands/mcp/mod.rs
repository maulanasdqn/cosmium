mod call;
mod protocol;
mod schema;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use clap::Args;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::domain::profile::ProfileRepository;
use crate::infrastructure::scraping::{SessionControl, SessionLimits, SessionStore};
use crate::presentation::cli::state::CliState;

#[derive(Debug, Args)]
pub struct McpArgs {
    #[arg(long, env = "COSMIUM_BINARY")]
    pub binary: Option<PathBuf>,

    #[arg(long, default_value_t = 4, env = "COSMIUM_MAX_SESSIONS", value_parser = clap::value_parser!(u16).range(1..))]
    pub max_sessions: u16,

    #[arg(long, default_value_t = 3600, env = "COSMIUM_SESSION_TTL_SECS")]
    pub session_ttl_secs: u64,
}

pub struct ToolContext {
    pub control: SessionControl,
    pub profile_repo: Arc<dyn ProfileRepository>,
    pub binary: PathBuf,
}

pub async fn execute(args: McpArgs, state: &CliState) -> Result<()> {
    let store = SessionStore::start(SessionLimits {
        max_sessions: usize::from(args.max_sessions),
        ttl: Duration::from_secs(args.session_ttl_secs),
    });
    let ctx = ToolContext {
        control: SessionControl::new(Arc::clone(&store)),
        profile_repo: Arc::clone(&state.profile_repo),
        binary: args.binary.unwrap_or_else(|| state.binary.clone()),
    };
    tracing::info!("MCP server is ready on stdio");
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut stdout = tokio::io::stdout();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = protocol::respond(&ctx, &line).await {
            stdout.write_all(reply.as_bytes()).await?;
            stdout.write_all(b"\n").await?;
            stdout.flush().await?;
        }
    }
    tracing::info!("MCP client closed stdin; closing browser sessions");
    store.close_all().await;
    Ok(())
}
