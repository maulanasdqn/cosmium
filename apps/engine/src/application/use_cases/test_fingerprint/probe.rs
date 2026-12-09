use super::matcher::Matcher;
use crate::domain::profile::Profile;

pub(crate) struct ProbeDef {
    pub id: &'static str,
    pub expression: String,
    pub expected: Matcher,
    pub expected_display: String,
    pub negate: bool,
}

pub struct ProbeResult {
    pub id: String,
    pub passed: bool,
    pub got: String,
    pub expected: String,
    pub error: Option<String>,
}

pub(crate) fn for_profile(p: &Profile) -> Vec<ProbeDef> {
    let mut probes = navigator_probes(p);
    probes.extend(device_probes(p));
    probes.extend(page_probes(p));
    probes.extend(super::probe_webgpu::webgpu_probes(p));
    probes.extend(super::probe_device_lists::device_list_probes(p));
    probes.extend(super::probe_lies::lie_probes());
    probes.extend(super::probe_lies_adv::advanced_lie_probes());
    probes.shrink_to_fit();
    probes
}

fn navigator_probes(p: &Profile) -> Vec<ProbeDef> {
    let lang0 = p.locale.languages.first().cloned().unwrap_or_default();
    let lang_array = format!(
        "[{}]",
        p.locale
            .languages
            .iter()
            .map(|l| format!("\"{l}\""))
            .collect::<Vec<_>>()
            .join(",")
    );
    vec![
        simple("webdriver", "String(navigator.webdriver)", "false"),
        simple(
            "webdriver_worker",
            r#"await new Promise((res)=>{const b=new Blob(["onmessage=()=>postMessage(String(navigator.webdriver))"],{type:"application/javascript"});const w=new Worker(URL.createObjectURL(b));w.onmessage=(e)=>res(e.data);w.postMessage(0);})"#,
            "undefined",
        ),
        simple(
            "platform",
            "navigator.platform",
            &p.identity.navigator_platform,
        ),
        simple("language", "navigator.language", &lang0),
        simple(
            "languages",
            "JSON.stringify(navigator.languages)",
            &lang_array,
        ),
        simple(
            "hardware_concurrency",
            "String(navigator.hardwareConcurrency)",
            &p.hardware.hardware_concurrency.to_string(),
        ),
        simple(
            "device_memory",
            "String(navigator.deviceMemory)",
            &p.hardware.device_memory_gb.to_string(),
        ),
        simple(
            "color_depth",
            "String(screen.colorDepth)",
            &p.screen.color_depth.to_string(),
        ),
        simple(
            "ua_data_platform",
            "(await navigator.userAgentData.getHighEntropyValues(['platform'])).platform",
            &p.identity.client_hints.platform,
        ),
    ]
}

fn device_probes(p: &Profile) -> Vec<ProbeDef> {
    let webgl_renderer_expr = "(()=>{const c=document.createElement('canvas').getContext('webgl');const e=c.getExtension('WEBGL_debug_renderer_info');return c.getParameter(e.UNMASKED_RENDERER_WEBGL);})()";
    vec![
        simple(
            "webgl_vendor",
            "(()=>{const c=document.createElement('canvas').getContext('webgl');const e=c.getExtension('WEBGL_debug_renderer_info');return c.getParameter(e.UNMASKED_VENDOR_WEBGL);})()",
            &p.gpu.vendor,
        ),
        simple("webgl_renderer", webgl_renderer_expr, &p.gpu.renderer),
        ProbeDef {
            id: "no_swiftshader",
            expression: webgl_renderer_expr.to_owned(),
            expected: Matcher::Contains("SwiftShader"),
            expected_display: "(no SwiftShader)".into(),
            negate: true,
        },
        simple(
            "timezone",
            "Intl.DateTimeFormat().resolvedOptions().timeZone",
            &p.locale.timezone,
        ),
        simple(
            "max_touch_points",
            "String(navigator.maxTouchPoints)",
            &p.hardware.max_touch_points.to_string(),
        ),
        simple(
            "audio_sample_rate",
            "String(new AudioContext().sampleRate)",
            &p.audio.sample_rate.to_string(),
        ),
        simple(
            "audio_base_latency",
            "String(new AudioContext().baseLatency)",
            &p.audio.base_latency.to_string(),
        ),
        simple(
            "audio_max_channel_count",
            "String(new AudioContext().destination.maxChannelCount)",
            &p.audio.max_channel_count.to_string(),
        ),
        simple(
            "screen_avail_width",
            "String(screen.availWidth)",
            &p.screen.avail_width.to_string(),
        ),
        simple(
            "screen_avail_height",
            "String(screen.availHeight)",
            &p.screen.avail_height.to_string(),
        ),
        simple(
            "device_pixel_ratio",
            "String(window.devicePixelRatio)",
            &p.screen.device_pixel_ratio.to_string(),
        ),
    ]
}

fn page_probes(p: &Profile) -> Vec<ProbeDef> {
    vec![
        simple(
            "user_agent",
            "navigator.userAgent",
            &crate::domain::runtime::user_agent_for(p),
        ),
        simple(
            "ua_data_arch",
            "(await navigator.userAgentData.getHighEntropyValues(['architecture'])).architecture",
            &p.identity.client_hints.architecture,
        ),
        simple(
            "ua_data_bitness",
            "(await navigator.userAgentData.getHighEntropyValues(['bitness'])).bitness",
            &p.identity.client_hints.bitness,
        ),
        simple(
            "ua_data_pv",
            "(await navigator.userAgentData.getHighEntropyValues(['platformVersion'])).platformVersion",
            &p.identity.client_hints.platform_version,
        ),
        simple("has_focus", "String(document.hasFocus())", "true"),
        simple("visibility", "document.visibilityState", "visible"),
        simple("pdf_viewer", "String(navigator.pdfViewerEnabled)", "true"),
        simple("chrome_app", "String(typeof window.chrome.app)", "object"),
        simple("chrome_csi", "String(typeof window.chrome.csi)", "function"),
        simple(
            "screen_width",
            "String(screen.width)",
            &p.screen.width.to_string(),
        ),
        simple(
            "screen_height",
            "String(screen.height)",
            &p.screen.height.to_string(),
        ),
        super::matcher::intl_locale_probe(
            p.locale.languages.first().map_or("en-US", String::as_str),
        ),
        simple(
            "intl_tz",
            "new Intl.DateTimeFormat().resolvedOptions().timeZone",
            &p.locale.timezone,
        ),
    ]
}

pub(super) fn simple(id: &'static str, expr: &str, expected: &str) -> ProbeDef {
    ProbeDef {
        id,
        expression: expr.to_owned(),
        expected: Matcher::Exact(expected.to_owned()),
        expected_display: expected.to_owned(),
        negate: false,
    }
}
