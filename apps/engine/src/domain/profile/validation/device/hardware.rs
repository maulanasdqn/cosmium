use crate::domain::profile::Profile;
use crate::domain::profile::validation::Diagnostic;

pub(crate) fn hardware_concurrency(p: &Profile) -> Vec<Diagnostic> {
    let n = p.hardware.hardware_concurrency;
    let mut out = Vec::new();
    if n < 2 {
        out.push(Diagnostic::err(
            "hardware.hardware_concurrency",
            "must be >= 2; single-core devices barely exist on real Chrome",
        ));
    }
    if !n.is_multiple_of(2) {
        out.push(Diagnostic::warn(
            "hardware.hardware_concurrency",
            format!("{n} is odd — most real CPUs report even core counts"),
        ));
    }
    out
}

pub(crate) fn device_memory(p: &Profile) -> Vec<Diagnostic> {
    let m = p.hardware.device_memory_gb;
    let allowed = [0.25_f32, 0.5, 1.0, 2.0, 4.0, 8.0];
    if allowed.iter().any(|a| (a - m).abs() < f32::EPSILON) {
        vec![]
    } else {
        vec![Diagnostic::err(
            "hardware.device_memory_gb",
            format!("Chrome rounds deviceMemory to {allowed:?}; got {m}"),
        )]
    }
}

const VALID_EFFECTIVE_TYPES: &[&str] = &["slow-2g", "2g", "3g", "4g"];

pub(crate) fn network_fields(p: &Profile) -> Vec<Diagnostic> {
    let Some(net) = &p.hardware.network else {
        return vec![];
    };
    let mut out = Vec::new();
    if !VALID_EFFECTIVE_TYPES.contains(&net.effective_type.as_str()) {
        out.push(Diagnostic::err(
            "hardware.network.effective_type",
            format!(
                "must be one of {VALID_EFFECTIVE_TYPES:?}; got {:?}",
                net.effective_type
            ),
        ));
    }
    if net.downlink <= 0.0 {
        out.push(Diagnostic::err(
            "hardware.network.downlink",
            "must be positive",
        ));
    }
    if net.rtt == 0 {
        out.push(Diagnostic::warn(
            "hardware.network.rtt",
            "zero RTT is unrealistic for any real connection",
        ));
    }
    out
}

pub(crate) fn storage_quota(p: &Profile) -> Vec<Diagnostic> {
    let Some(quota) = p.hardware.storage_quota_bytes else {
        return vec![];
    };
    if quota < 1_000_000_000 {
        return vec![Diagnostic::warn(
            "hardware.storage_quota_bytes",
            format!("quota {quota} bytes < 1 GB looks implausible for a desktop browser"),
        )];
    }
    vec![]
}

pub(crate) fn battery_fields(p: &Profile) -> Vec<Diagnostic> {
    let Some(bat) = &p.hardware.battery else {
        return vec![];
    };
    let mut out = Vec::new();
    if !(0.0..=1.0).contains(&bat.level) {
        out.push(Diagnostic::err(
            "hardware.battery.level",
            format!("must be 0.0–1.0; got {}", bat.level),
        ));
    }
    if bat.charging && bat.discharging_time_seconds.is_some() {
        out.push(Diagnostic::warn(
            "hardware.battery.discharging_time_seconds",
            "should be null when charging",
        ));
    }
    if !bat.charging && bat.charging_time_seconds == Some(0) {
        out.push(Diagnostic::warn(
            "hardware.battery.charging_time_seconds",
            "should not be 0 when not charging",
        ));
    }
    out
}

pub(crate) fn ram_cores_plausible(p: &Profile) -> Vec<Diagnostic> {
    let cores = f64::from(p.hardware.hardware_concurrency);
    let ram = p.hardware.device_memory_gb;
    if cores >= 8.0 && ram <= 1.0 {
        return vec![Diagnostic::warn(
            "hardware",
            "implausible combo: many cores with very little RAM looks synthetic",
        )];
    }
    if cores <= 2.0 && ram >= 8.0 {
        return vec![Diagnostic::warn(
            "hardware",
            "implausible combo: few cores with lots of RAM looks synthetic",
        )];
    }
    vec![]
}
