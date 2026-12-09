use crate::application::use_cases::stealth_config::build_stealth_config;
use crate::domain::profile::Profile;

fn fixture() -> Profile {
    let raw = include_str!("../../../profiles/win11_rtx3060_en-us.json");
    serde_json::from_str(raw).expect("fixture parses")
}

#[test]
fn connection_script_embeds_profile_values() {
    let p = fixture();
    let cfg = build_stealth_config(&p);
    let js = cfg.connection_script();
    assert!(js.contains(&format!("{}", cfg.connection_rtt)));
    assert!(js.contains(&format!("{}", cfg.connection_downlink)));
    assert!(js.contains("effectiveType"));
    assert!(js.contains("'wifi'"));
    assert!(js.contains("NetworkInformation") || js.contains("proto"));
}

#[test]
fn storage_script_embeds_quota_and_usage() {
    let p = fixture();
    let cfg = build_stealth_config(&p);
    let js = cfg.storage_script();
    assert!(js.contains(&cfg.storage_quota.to_string()));
    assert!(js.contains(&cfg.storage_usage.to_string()));
    assert!(js.contains("estimate"));
}

#[test]
fn performance_script_uses_noise_seed() {
    let p = fixture();
    let cfg = build_stealth_config(&p);
    let js = cfg.performance_script();
    assert!(js.contains("first-paint"));
    assert!(js.contains("first-contentful-paint"));
    assert!(js.contains("PerformancePaintTiming"));

    let p2 = fixture();
    let cfg2 = build_stealth_config(&p2);
    assert_eq!(
        cfg.performance_script(),
        cfg2.performance_script(),
        "same seed produces same script"
    );
}

#[test]
fn touch_script_removes_ontouchstart_when_zero() {
    let p = fixture();
    let mut cfg = build_stealth_config(&p);
    cfg.max_touch_points = 0;
    let js = cfg.touch_script();
    assert!(js.contains("delete window.ontouchstart"));
    assert!(!js.contains("maxTouchPoints"));
}

#[test]
fn touch_script_adds_ontouchstart_when_positive() {
    let p = fixture();
    let mut cfg = build_stealth_config(&p);
    cfg.max_touch_points = 5;
    let js = cfg.touch_script();
    assert!(js.contains("ontouchstart"));
    assert!(js.contains("maxTouchPoints"));
    assert!(js.contains('5'));
}

#[test]
fn webrtc_script_filters_private_ips() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.webrtc_script();
    assert!(js.contains("RTCPeerConnection"));
    assert!(js.contains("setLocalDescription"));
    assert!(js.contains("createOffer"));
    assert!(js.contains("createAnswer"));
    assert!(js.contains("10\\."));
    assert!(js.contains("192\\.168\\."));
    assert!(js.contains("onicecandidate"));
}
