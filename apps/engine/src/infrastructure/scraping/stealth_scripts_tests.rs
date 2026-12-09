use crate::application::use_cases::stealth_config::build_stealth_config;
use crate::domain::profile::Profile;

fn fixture() -> Profile {
    let raw = include_str!("../../../profiles/win11_rtx3060_en-us.json");
    serde_json::from_str(raw).expect("fixture parses")
}

#[test]
fn intl_script_injects_profile_timezone() {
    let p = fixture();
    let cfg = build_stealth_config(&p);
    let js = cfg.intl_script();
    assert!(js.contains(&cfg.timezone), "timezone injected");
    assert!(js.contains("DateTimeFormat"));
    assert!(js.contains("timeZone"));
}

#[test]
fn navigator_overrides_embed_all_fields() {
    let p = fixture();
    let cfg = build_stealth_config(&p);
    let js = cfg.navigator_overrides_script();
    assert!(js.contains(&cfg.hardware_concurrency.to_string()));
    assert!(js.contains(&format!("{}", cfg.device_memory)));
    assert!(js.contains("hardwareConcurrency"));
    assert!(js.contains("deviceMemory"));
    assert!(js.contains("languages"));
}

#[test]
fn screen_script_embeds_dimensions() {
    let p = fixture();
    let cfg = build_stealth_config(&p);
    let js = cfg.screen_script();
    assert!(js.contains(&cfg.screen_width.to_string()));
    assert!(js.contains(&cfg.screen_height.to_string()));
    assert!(js.contains(&cfg.avail_width.to_string()));
    assert!(js.contains(&cfg.avail_height.to_string()));
}

#[test]
fn screen_script_includes_is_extended_and_prefers() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.screen_script();
    assert!(js.contains("isExtended"));
    assert!(js.contains("prefers-color-scheme"));
    assert!(js.contains("prefers-reduced-motion"));
}

#[test]
fn browser_state_script_embeds_history_and_extensions() {
    let p = fixture();
    let cfg = build_stealth_config(&p);
    let js = cfg.browser_state_script();
    assert!(js.contains(&cfg.history_length.to_string()));
    assert!(js.contains("chrome.management"));
}
