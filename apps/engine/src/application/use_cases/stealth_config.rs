use crate::domain::profile::Profile;
use crate::infrastructure::scraping::stealth::StealthConfig;

pub fn build_stealth_config(p: &Profile) -> StealthConfig {
    let ch = &p.identity.client_hints;
    let (brands_json, fvl_json, full_ver) = brand_jsons(p);
    let seed_hex: String = p.canvas_noise.seed.chars().take(8).collect();
    let noise_seed = u32::from_str_radix(&seed_hex, 16).unwrap_or(0xDEAD_BEEF);
    let locale = p.locale.languages.first().cloned().unwrap_or_default();
    let ua = crate::domain::runtime::user_agent_for(p);
    let extensions_json = extensions_json(p);
    let (voices_json, webgpu_vendor, webgpu_architecture, webgpu_device) = voice_and_gpu(p);

    StealthConfig {
        brands_json,
        full_version_list_json: fvl_json,
        platform: ch.platform.clone(),
        navigator_platform: p.identity.navigator_platform.clone(),
        platform_version: ch.platform_version.clone(),
        architecture: ch.architecture.clone(),
        bitness: ch.bitness.clone(),
        model: ch.model.clone(),
        mobile: ch.mobile,
        wow64: ch.wow64,
        full_version: full_ver,
        screen_width: p.screen.width,
        screen_height: p.screen.height,
        avail_width: p.screen.avail_width,
        avail_height: p.screen.avail_height,
        avail_left: p.screen.avail_left,
        avail_top: p.screen.avail_top,
        color_depth: p.screen.color_depth,
        device_pixel_ratio: p.screen.device_pixel_ratio,
        locale,
        timezone: p.locale.timezone.clone(),
        noise_seed,
        user_agent: ua,
        accept_language: crate::domain::runtime::accept_lang_switch_value(
            &p.locale.accept_language,
        ),
        history_length: p.browser_state.history_length,
        download_count: p.browser_state.download_count,
        extensions_json,
        languages_json: serde_json::to_string(&p.locale.languages).unwrap_or_default(),
        hardware_concurrency: p.hardware.hardware_concurrency,
        device_memory: p.hardware.device_memory_gb,
        webgl_vendor: p.gpu.vendor.clone(),
        webgl_renderer: p.gpu.renderer.clone(),
        audio_base_latency: p.audio.base_latency,
        connection_effective_type: p
            .hardware
            .network
            .as_ref()
            .map_or_else(|| "4g".to_owned(), |n| n.effective_type.clone()),
        connection_downlink: p.hardware.network.as_ref().map_or(10.0, |n| n.downlink),
        connection_rtt: p.hardware.network.as_ref().map_or(50, |n| n.rtt),
        connection_save_data: p.hardware.network.as_ref().is_some_and(|n| n.save_data),
        storage_quota: p.hardware.storage_quota_bytes.unwrap_or(299_804_325_552),
        storage_usage: p.hardware.storage_usage_bytes.unwrap_or(82_345_127),
        max_touch_points: p.hardware.max_touch_points,
        battery_charging: p.hardware.battery.as_ref().is_none_or(|b| b.charging),
        battery_level: p.hardware.battery.as_ref().map_or(1.0, |b| b.level),
        battery_charging_time: bat_time(
            p.hardware
                .battery
                .as_ref()
                .and_then(|b| b.charging_time_seconds),
            0.0,
        ),
        battery_discharging_time: bat_time(
            p.hardware
                .battery
                .as_ref()
                .and_then(|b| b.discharging_time_seconds),
            f64::INFINITY,
        ),
        voices_json,
        webgpu_vendor,
        webgpu_architecture,
        webgpu_device,
        media_devices_json: media_devices_json(p),
    }
}

fn brand_jsons(p: &Profile) -> (String, String, String) {
    let full_ver = p
        .chrome_version
        .clone()
        .unwrap_or_else(|| extract_chrome_version(&p.identity.user_agent));
    let generated = crate::domain::runtime::chrome_brands(&full_ver);
    let to_json = |list: &[crate::domain::runtime::BrandVersion]| {
        let v: Vec<_> = list
            .iter()
            .map(|b| serde_json::json!({"brand": b.brand, "version": b.version}))
            .collect();
        serde_json::to_string(&v).unwrap_or_default()
    };
    (
        to_json(&generated.major),
        to_json(&generated.full),
        full_ver,
    )
}

fn voice_and_gpu(p: &Profile) -> (String, String, String, String) {
    let voices: Vec<serde_json::Value> = p
        .voices
        .iter()
        .map(|v| {
            serde_json::json!({
                "name": v.name, "lang": v.lang, "default": v.default,
                "localService": v.local_service, "voiceURI": v.voice_uri,
            })
        })
        .collect();
    let vj = serde_json::to_string(&voices).unwrap_or_default();
    let (gv, ga, gd) = p.gpu.webgpu_adapter.as_ref().map_or_else(
        || (String::new(), String::new(), String::new()),
        |a| (a.vendor.clone(), a.architecture.clone(), a.device.clone()),
    );
    (vj, gv, ga, gd)
}

fn media_devices_json(p: &Profile) -> String {
    let entries: Vec<serde_json::Value> = p
        .media_devices
        .iter()
        .map(|d| {
            serde_json::json!({
                "kind": d.kind, "label": d.label,
                "deviceId": d.device_id, "groupId": d.group_id,
            })
        })
        .collect();
    serde_json::to_string(&entries).unwrap_or_default()
}

fn extensions_json(p: &Profile) -> String {
    let entries: Vec<serde_json::Value> = p
        .browser_state
        .extensions
        .iter()
        .map(|e| {
            serde_json::json!({
                "id": e.id, "name": e.name, "version": e.version,
                "type": "extension", "enabled": true, "mayDisable": true,
            })
        })
        .collect();
    serde_json::to_string(&entries).unwrap_or_default()
}

fn bat_time(seconds: Option<u64>, default: f64) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "battery times are small enough")]
    seconds.map_or(default, |s| s as f64)
}

fn extract_chrome_version(ua: &str) -> String {
    ua.split("Chrome/")
        .nth(1)
        .and_then(|s| s.split_whitespace().next())
        .unwrap_or("135.0.0.0")
        .to_owned()
}
