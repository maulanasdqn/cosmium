use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyPolicy {
    Off,
    #[default]
    Warn,
    Block,
}

impl FromStr for ProxyPolicy {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "off" => Ok(Self::Off),
            "warn" => Ok(Self::Warn),
            "block" => Ok(Self::Block),
            other => Err(format!(
                "unknown proxy policy '{other}'; use off, warn or block"
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyGuard {
    #[serde(default)]
    pub policy: ProxyPolicy,
    #[serde(default)]
    pub is_proxy_required: bool,
}

#[cfg(test)]
mod tests {
    use super::ProxyPolicy;

    #[test]
    fn parses_policy_names() {
        assert_eq!("block".parse::<ProxyPolicy>(), Ok(ProxyPolicy::Block));
        assert!("strict".parse::<ProxyPolicy>().is_err());
    }
}
