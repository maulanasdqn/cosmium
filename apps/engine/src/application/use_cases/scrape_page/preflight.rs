use anyhow::{Result, bail};

use crate::application::use_cases::check_proxy::{fetch_proxy_check, get_proxy_label};
use crate::domain::profile::Locale;
use crate::domain::scraping::{ExitMismatch, ProxyGuard, ProxyPolicy};

pub(super) async fn validate_proxy(
    guard: ProxyGuard,
    proxy: Option<&str>,
    locale: &Locale,
) -> Result<()> {
    let Some(url) = proxy else {
        if guard.is_proxy_required {
            bail!(
                "the scrape has no proxy, but a proxy is required; set --proxy or --proxy-file, or remove --require-proxy"
            );
        }
        return Ok(());
    };
    if guard.policy == ProxyPolicy::Off {
        return Ok(());
    }
    let label = get_proxy_label(url);
    let Some(check) = fetch_proxy_check(url, locale).await else {
        if guard.policy == ProxyPolicy::Block {
            bail!(
                "proxy {label} did not answer the exit IP lookup; check that the proxy works, or set the proxy policy to warn"
            );
        }
        tracing::warn!(proxy = %label, "exit IP lookup through the proxy failed");
        return Ok(());
    };
    let exit = &check.exit;
    tracing::info!(
        proxy = %label,
        ip = exit.ip,
        country = exit.country_code,
        tz = exit.timezone,
        latency_ms = exit.latency_ms,
        "checked proxy exit IP"
    );
    for mismatch in &check.mismatches {
        tracing::warn!(proxy = %label, "{mismatch}");
    }
    if guard.policy == ProxyPolicy::Block {
        if let Some(mismatch) = check
            .mismatches
            .iter()
            .find(|m| ExitMismatch::is_blocking(m))
        {
            bail!("proxy policy block stopped the launch: {mismatch}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_proxy;
    use crate::domain::profile::Locale;
    use crate::domain::scraping::{ProxyGuard, ProxyPolicy};

    fn locale() -> Locale {
        Locale {
            languages: vec!["en-US".to_owned()],
            accept_language: "en-US".to_owned(),
            timezone: "America/New_York".to_owned(),
            currency: None,
        }
    }

    #[tokio::test]
    async fn required_proxy_stops_a_launch_without_one() {
        let guard = ProxyGuard {
            policy: ProxyPolicy::Warn,
            is_proxy_required: true,
        };
        assert!(validate_proxy(guard, None, &locale()).await.is_err());
        assert!(
            validate_proxy(ProxyGuard::default(), None, &locale())
                .await
                .is_ok()
        );
    }
}
