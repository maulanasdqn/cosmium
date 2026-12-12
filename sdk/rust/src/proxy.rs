use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyPolicy {
    Off,
    #[default]
    Warn,
    Block,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct ProxyGuard {
    pub policy: ProxyPolicy,
    pub is_proxy_required: bool,
}
