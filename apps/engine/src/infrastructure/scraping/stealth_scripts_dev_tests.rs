use crate::application::use_cases::stealth_config::build_stealth_config;
use crate::domain::profile::Profile;

fn fixture() -> Profile {
    let raw = include_str!("../../../profiles/win11_rtx3060_en-us.json");
    serde_json::from_str(raw).expect("fixture parses")
}

#[test]
fn media_devices_script_embeds_enumerate() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.media_devices_script();
    assert!(js.contains("enumerateDevices"));
    assert!(js.contains("MediaDeviceInfo"));
}

#[test]
fn media_devices_script_contains_kinds() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.media_devices_script();
    assert!(js.contains("audioinput") || js.contains("kind"));
}

#[test]
fn notification_script_overrides_request_permission() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.notification_script();
    assert!(js.contains("requestPermission"));
    assert!(js.contains("Notification.permission"));
}

#[test]
fn inner_dimensions_script_uses_avail_sizes() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.inner_dimensions_script();
    assert!(js.contains(&cfg.avail_width.to_string()));
    assert!(js.contains("innerWidth"));
    assert!(js.contains("innerHeight"));
}
