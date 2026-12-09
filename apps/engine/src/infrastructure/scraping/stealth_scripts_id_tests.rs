use crate::application::use_cases::stealth_config::build_stealth_config;
use crate::domain::profile::Profile;

fn fixture() -> Profile {
    let raw = include_str!("../../../profiles/win11_rtx3060_en-us.json");
    serde_json::from_str(raw).expect("fixture parses")
}

#[test]
fn timezone_offset_script_uses_profile_timezone() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.timezone_offset_script();
    assert!(js.contains("getTimezoneOffset"));
    assert!(js.contains(&cfg.timezone));
}

#[test]
fn voices_script_embeds_voice_data() {
    let cfg = build_stealth_config(&fixture());
    let js = cfg.voices_script();
    assert!(js.contains("getVoices"));
    assert!(js.contains("SpeechSynthesisVoice"));
}

#[test]
fn webgpu_script_embeds_adapter_info() {
    let cfg = build_stealth_config(&fixture());
    if cfg.webgpu_vendor.is_empty() {
        return;
    }
    let js = cfg.webgpu_script();
    assert!(js.contains("requestAdapter"));
    assert!(js.contains(&cfg.webgpu_vendor));
}

#[test]
fn webgpu_script_empty_when_no_adapter() {
    let mut cfg = build_stealth_config(&fixture());
    cfg.webgpu_vendor = String::new();
    let js = cfg.webgpu_script();
    assert!(js.is_empty());
}
