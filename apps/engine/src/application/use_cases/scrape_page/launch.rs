use std::hash::{DefaultHasher, Hash, Hasher};

use anyhow::Result;

use crate::application::use_cases::browser_launch::{LaunchOptions, start_browser};
use crate::domain::profile::Profile;
use crate::domain::runtime::user_data_dir_for;
use crate::domain::scraping::request::ProxyConfig;
use crate::infrastructure::scraping::pool::PooledBrowser;

use super::ScrapePageInput;

pub(super) fn pool_key(profile_name: &str, proxy: Option<&str>) -> String {
    user_data_dir_for(profile_name, proxy)
        .to_string_lossy()
        .into_owned()
}

pub(super) fn config_id(input: &ScrapePageInput, profile: &Profile) -> u64 {
    let mut hasher = DefaultHasher::new();
    input.binary.hash(&mut hasher);
    input.headful.hash(&mut hasher);
    input.geo_sync.hash(&mut hasher);
    serde_json::to_string(profile)
        .unwrap_or_default()
        .hash(&mut hasher);
    hasher.finish()
}

pub(super) async fn launch(
    input: &ScrapePageInput,
    profile: Profile,
    proxy: Option<ProxyConfig>,
    config_id: u64,
) -> Result<PooledBrowser> {
    let opts = LaunchOptions {
        binary: input.binary.clone(),
        headful: input.headful,
        geo_sync: input.geo_sync,
        proxy_guard: input.proxy_guard,
        data_dir: None,
    };
    let started = start_browser(&opts, profile, proxy.as_ref()).await?;
    Ok(PooledBrowser::new(
        started.scraper,
        started.session,
        started.forwarder,
        config_id,
    ))
}
