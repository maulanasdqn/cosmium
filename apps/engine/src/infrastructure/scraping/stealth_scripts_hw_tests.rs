use crate::application::use_cases::stealth_config::build_stealth_config;
use crate::domain::profile::Profile;

fn fixture() -> Profile {
    let raw = include_str!("../../../profiles/win11_rtx3060_en-us.json");
    serde_json::from_str(raw).expect("fixture parses")
}

#[test]
fn battery_script_embeds_profile_values() {
    let p = fixture();
    let cfg = build_stealth_config(&p);
    let js = cfg.battery_script();
    assert!(js.contains("getBattery"));
    assert!(js.contains("BatteryManager"));
    assert!(js.contains("charging"));
    assert!(js.contains("level"));
}

#[test]
fn battery_script_handles_infinity() {
    let mut cfg = build_stealth_config(&fixture());
    cfg.battery_discharging_time = f64::INFINITY;
    let js = cfg.battery_script();
    assert!(js.contains("Infinity"), "infinity preserved in JS");
}

#[test]
fn orientation_script_landscape_for_wide_screen() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.orientation_script();
    assert!(js.contains("landscape-primary"));
}

#[test]
fn orientation_script_portrait_for_tall_screen() {
    let mut cfg = build_stealth_config(&fixture());
    cfg.screen_width = 1080;
    cfg.screen_height = 1920;
    let js = cfg.orientation_script();
    assert!(js.contains("portrait-primary"));
}
