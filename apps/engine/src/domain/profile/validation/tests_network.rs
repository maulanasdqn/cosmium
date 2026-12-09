use super::*;
use crate::domain::profile::*;

fn fixture() -> Profile {
    let raw = include_str!("../../../../profiles/win11_rtx3060_en-us.json");
    serde_json::from_str(raw).expect("fixture parses")
}

#[test]
fn valid_network_passes() {
    let p = fixture();
    let diags = validate(&p);
    assert!(
        !diags
            .iter()
            .any(|d| d.field.starts_with("hardware.network")),
        "fixture network should be clean"
    );
}

#[test]
fn detects_invalid_effective_type() {
    let mut p = fixture();
    if let Some(net) = p.hardware.network.as_mut() {
        net.effective_type = "5g".to_owned();
    }
    let diags = validate(&p);
    assert!(
        diags
            .iter()
            .any(|d| d.severity == Severity::Error && d.field == "hardware.network.effective_type")
    );
}

#[test]
fn detects_zero_rtt_warning() {
    let mut p = fixture();
    if let Some(net) = p.hardware.network.as_mut() {
        net.rtt = 0;
    }
    let diags = validate(&p);
    assert!(
        diags
            .iter()
            .any(|d| d.severity == Severity::Warning && d.field == "hardware.network.rtt")
    );
}

#[test]
fn detects_negative_downlink() {
    let mut p = fixture();
    if let Some(net) = p.hardware.network.as_mut() {
        net.downlink = -1.0;
    }
    let diags = validate(&p);
    assert!(
        diags
            .iter()
            .any(|d| d.severity == Severity::Error && d.field == "hardware.network.downlink")
    );
}

#[test]
fn detects_implausible_storage_quota() {
    let mut p = fixture();
    p.hardware.storage_quota_bytes = Some(500_000);
    let diags = validate(&p);
    assert!(
        diags
            .iter()
            .any(|d| d.severity == Severity::Warning && d.field == "hardware.storage_quota_bytes")
    );
}

#[test]
fn detects_battery_level_out_of_range() {
    let mut p = fixture();
    if let Some(bat) = p.hardware.battery.as_mut() {
        bat.level = 1.5;
    }
    let diags = validate(&p);
    assert!(
        diags
            .iter()
            .any(|d| d.severity == Severity::Error && d.field == "hardware.battery.level")
    );
}

#[test]
fn detects_discharging_time_while_charging() {
    let mut p = fixture();
    if let Some(bat) = p.hardware.battery.as_mut() {
        bat.charging = true;
        bat.discharging_time_seconds = Some(14400);
    }
    let diags = validate(&p);
    assert!(diags.iter().any(|d| d.severity == Severity::Warning
        && d.field == "hardware.battery.discharging_time_seconds"));
}
