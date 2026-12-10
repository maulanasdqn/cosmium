use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

use crate::domain::profile::Locale;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitInfo {
    pub ip: String,
    pub country_code: String,
    pub timezone: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitMismatch {
    TimezoneOffset {
        profile: String,
        exit: String,
    },
    LanguageRegion {
        language: String,
        exit_country: String,
    },
}

impl ExitMismatch {
    pub const fn is_blocking(&self) -> bool {
        matches!(self, Self::TimezoneOffset { .. })
    }
}

impl fmt::Display for ExitMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimezoneOffset { profile, exit } => write!(
                f,
                "profile timezone {profile} has a different UTC offset than the exit IP timezone {exit}; set locale.timezone to {exit} or use geo_sync"
            ),
            Self::LanguageRegion {
                language,
                exit_country,
            } => write!(
                f,
                "first language {language} does not match the exit IP country {exit_country}"
            ),
        }
    }
}

pub fn find_exit_mismatches(
    locale: &Locale,
    exit: &ExitInfo,
    at: DateTime<Utc>,
) -> Vec<ExitMismatch> {
    let mut out = Vec::new();
    if let (Some(profile_offset), Some(exit_offset)) = (
        get_utc_offset(&locale.timezone, at),
        get_utc_offset(&exit.timezone, at),
    ) {
        if profile_offset != exit_offset {
            out.push(ExitMismatch::TimezoneOffset {
                profile: locale.timezone.clone(),
                exit: exit.timezone.clone(),
            });
        }
    }
    if let Some(language) = locale.languages.first() {
        let region = language.rsplit('-').next().unwrap_or_default();
        let has_region = region.len() == 2 && region != language.as_str();
        if has_region && !region.eq_ignore_ascii_case(&exit.country_code) {
            out.push(ExitMismatch::LanguageRegion {
                language: language.clone(),
                exit_country: exit.country_code.clone(),
            });
        }
    }
    out
}

fn get_utc_offset(timezone: &str, at: DateTime<Utc>) -> Option<i32> {
    let tz = Tz::from_str(timezone).ok()?;
    Some(
        tz.offset_from_utc_datetime(&at.naive_utc())
            .fix()
            .local_minus_utc(),
    )
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::{ExitInfo, ExitMismatch, find_exit_mismatches};
    use crate::domain::profile::Locale;

    fn locale(language: &str, timezone: &str) -> Locale {
        Locale {
            languages: vec![language.to_owned()],
            accept_language: language.to_owned(),
            timezone: timezone.to_owned(),
            currency: None,
        }
    }

    fn exit(country: &str, timezone: &str) -> ExitInfo {
        ExitInfo {
            ip: "203.0.113.7".to_owned(),
            country_code: country.to_owned(),
            timezone: timezone.to_owned(),
            latency_ms: 80,
        }
    }

    const fn january() -> DateTime<Utc> {
        DateTime::from_timestamp(1_767_225_600, 0).expect("valid timestamp")
    }

    #[test]
    fn same_offset_and_region_is_clean() {
        let found = find_exit_mismatches(
            &locale("en-US", "America/Detroit"),
            &exit("US", "America/New_York"),
            january(),
        );
        assert!(found.is_empty());
    }

    #[test]
    fn different_offset_blocks() {
        let found = find_exit_mismatches(
            &locale("en-US", "America/New_York"),
            &exit("US", "America/Los_Angeles"),
            january(),
        );
        assert_eq!(found.len(), 1);
        assert!(found.iter().all(ExitMismatch::is_blocking));
    }

    #[test]
    fn region_mismatch_only_warns() {
        let found = find_exit_mismatches(
            &locale("de-DE", "Europe/Berlin"),
            &exit("FR", "Europe/Paris"),
            january(),
        );
        assert_eq!(found.len(), 1);
        assert!(!found.iter().any(ExitMismatch::is_blocking));
    }

    #[test]
    fn language_without_region_is_not_compared() {
        let found = find_exit_mismatches(
            &locale("ja", "Asia/Tokyo"),
            &exit("JP", "Asia/Tokyo"),
            january(),
        );
        assert!(found.is_empty());
    }
}
