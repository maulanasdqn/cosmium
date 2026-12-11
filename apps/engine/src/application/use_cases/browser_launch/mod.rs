mod preflight;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};

use crate::application::use_cases::stealth_config::build_stealth_config;
use crate::domain::profile::Profile;
use crate::domain::runtime::browser::LaunchSpec;
use crate::domain::runtime::{
    fontconfig_for, force_proxied_webrtc, profile_to_env, profile_to_flags, user_data_dir_for,
};
use crate::domain::scraping::ProxyGuard;
use crate::domain::scraping::port::BrowserSession;
use crate::domain::scraping::request::ProxyConfig;
use crate::infrastructure::runtime::CdpSessionRuntime;
use crate::infrastructure::scraping::{ChromiumScraper, ProxyForwarder};

const STRIP_AUTOMATION_TELLS: &str = "--cosmium-strip-automation-tells";

pub struct LaunchOptions {
    pub binary: PathBuf,
    pub headful: bool,
    pub geo_sync: bool,
    pub proxy_guard: ProxyGuard,
    pub data_dir: Option<PathBuf>,
}

pub struct StartedBrowser {
    pub scraper: ChromiumScraper,
    pub session: Arc<dyn BrowserSession>,
    pub forwarder: Option<ProxyForwarder>,
    pub profile: Profile,
}

pub async fn start_browser(
    opts: &LaunchOptions,
    mut profile: Profile,
    proxy: Option<&ProxyConfig>,
) -> Result<StartedBrowser> {
    let proxy_url = proxy.map(|p| p.url.as_str());
    if opts.geo_sync
        && let Some(tz) = crate::infrastructure::geo::exit_timezone(proxy_url).await
    {
        profile.locale.timezone = tz;
    }
    preflight::validate_proxy(opts.proxy_guard, proxy_url, &profile.locale).await?;

    let mut flags = base_flags(opts.headful, &profile, proxy.is_some());
    let forwarder = match proxy {
        Some(p) => ProxyForwarder::start(p).await,
        None => None,
    };
    match (&forwarder, proxy) {
        (Some(fwd), _) => flags.push(fwd.chrome_flag()),
        (None, Some(p)) if p.is_wireguard() => bail!(
            "the WireGuard tunnel for {} failed to start; read the log for the cause, then check the config file",
            p.url
        ),
        (None, Some(p)) => flags.push(format!("--proxy-server={}", p.url)),
        (None, None) => {}
    }

    let session: Arc<dyn BrowserSession> = Arc::new(CdpSessionRuntime::new());
    let data_dir = opts
        .data_dir
        .clone()
        .unwrap_or_else(|| user_data_dir_for(&profile.name, proxy_url));
    let spec = LaunchSpec {
        flags,
        urls: Vec::new(),
        env: profile_to_env(&profile),
        user_data_dir: Some(data_dir),
        fontconfig: Some(fontconfig_for(&profile)),
    };
    let endpoint = session
        .launch_with_cdp(&opts.binary, spec)
        .await
        .with_context(|| format!("launching {}", opts.binary.display()))?;
    tracing::info!(profile = %profile.name, proxied = proxy.is_some(), "launched browser");

    let scraper =
        ChromiumScraper::from_browser(endpoint.browser, Some(build_stealth_config(&profile)));
    Ok(StartedBrowser {
        scraper,
        session,
        forwarder,
        profile,
    })
}

fn base_flags(headful: bool, profile: &Profile, proxied: bool) -> Vec<String> {
    let mut flags = profile_to_flags(profile);
    if !headful {
        flags.push("--headless=new".into());
    }
    if !flags
        .iter()
        .any(|f| f.contains("cosmium-strip-automation-tells"))
    {
        flags.push(STRIP_AUTOMATION_TELLS.into());
    }
    if proxied {
        force_proxied_webrtc(&mut flags);
    }
    flags
}
