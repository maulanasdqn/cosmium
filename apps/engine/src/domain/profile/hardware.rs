use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[expect(
    clippy::struct_field_names,
    reason = "mirrors navigator.hardwareConcurrency in the profile schema"
)]
pub struct Hardware {
    pub hardware_concurrency: u32,
    pub device_memory_gb: f32,
    pub max_touch_points: u32,
    #[serde(default)]
    pub battery: Option<Battery>,
    #[serde(default)]
    pub network: Option<Network>,
    #[serde(default)]
    pub storage_quota_bytes: Option<u64>,
    #[serde(default)]
    pub storage_usage_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Battery {
    pub charging: bool,
    pub level: f32,
    pub charging_time_seconds: Option<u64>,
    pub discharging_time_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Network {
    pub effective_type: String,
    pub downlink: f64,
    pub rtt: u32,
    #[serde(default)]
    pub save_data: bool,
}
