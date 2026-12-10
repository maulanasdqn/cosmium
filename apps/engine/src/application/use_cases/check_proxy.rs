use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};

use crate::domain::profile::Locale;
use crate::domain::scraping::{ExitInfo, ExitMismatch, find_exit_mismatches};
use crate::infrastructure::geo;

pub struct ProxyCheck {
    pub exit: ExitInfo,
    pub mismatches: Vec<ExitMismatch>,
}

pub async fn fetch_proxy_check(proxy: &str, locale: &Locale) -> Option<ProxyCheck> {
    let exit = geo::fetch_exit(Some(proxy)).await?;
    let mismatches = find_exit_mismatches(locale, &exit, get_now());
    Some(ProxyCheck { exit, mismatches })
}

pub fn get_proxy_label(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.rsplit_once('@').map_or(rest, |(_, host)| host)
}

fn get_now() -> DateTime<Utc> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    DateTime::from_timestamp(secs, 0).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::get_proxy_label;

    #[test]
    fn label_hides_credentials() {
        assert_eq!(
            get_proxy_label("http://user:pa@ss@10.0.0.1:8080"),
            "10.0.0.1:8080"
        );
        assert_eq!(get_proxy_label("socks5://10.0.0.1:1080"), "10.0.0.1:1080");
        assert_eq!(get_proxy_label("10.0.0.1:3128"), "10.0.0.1:3128");
    }
}
