use crate::domain::profile::Profile;
use crate::domain::profile::validation::Diagnostic;

use super::webgpu_limits::KNOWN_LIMITS;

const CANVAS_FORMATS: [&str; 2] = ["bgra8unorm", "rgba8unorm"];

pub(crate) fn webgpu_matches_webgl(p: &Profile) -> Vec<Diagnostic> {
    let Some(adapter) = &p.gpu.webgpu_adapter else {
        return vec![];
    };
    let mut out = Vec::new();
    let webgl = format!("{} {}", p.gpu.vendor, p.gpu.renderer).to_lowercase();
    if !webgl.contains(&adapter.vendor.to_lowercase()) {
        out.push(Diagnostic::err(
            "gpu.webgpu_adapter.vendor",
            format!(
                "WebGPU vendor '{}' does not appear in the WebGL vendor or renderer; sites compare the two",
                adapter.vendor
            ),
        ));
    }
    match (adapter.subgroup_min_size, adapter.subgroup_max_size) {
        (Some(min), Some(max)) if min == 0 || min > max => out.push(Diagnostic::err(
            "gpu.webgpu_adapter.subgroup_min_size",
            "subgroup_min_size must be non-zero and not larger than subgroup_max_size",
        )),
        (Some(_), Some(_)) => {}
        _ => out.push(Diagnostic::warn(
            "gpu.webgpu_adapter",
            "without subgroup_min_size and subgroup_max_size the real GPU's subgroup sizes leak through adapter.info",
        )),
    }
    if p.identity.client_hints.platform == "Linux" && adapter.vendor.eq_ignore_ascii_case("amd") {
        out.push(Diagnostic::warn(
            "gpu.webgpu_adapter",
            "stable Chrome on Linux returns no WebGPU adapter for AMD GPUs; remove webgpu_adapter so requestAdapter() returns null",
        ));
    }
    for feature in &adapter.extra_features {
        out.push(Diagnostic::warn(
            "gpu.webgpu_adapter.extra_features",
            format!(
                "extra feature '{feature}' is shown but must also run; on a software adapter a shader that uses it fails to compile"
            ),
        ));
    }
    match adapter.canvas_format.as_deref() {
        Some(format) if !CANVAS_FORMATS.contains(&format) => out.push(Diagnostic::err(
            "gpu.webgpu_adapter.canvas_format",
            format!("canvas_format '{format}' must be bgra8unorm or rgba8unorm"),
        )),
        None if !matches!(
            p.identity.client_hints.platform.as_str(),
            "Linux" | "Android"
        ) =>
        {
            out.push(Diagnostic::warn(
                "gpu.webgpu_adapter.canvas_format",
                "Chrome on Windows and macOS prefers bgra8unorm; without canvas_format a Linux host shows rgba8unorm",
            ));
        }
        _ => {}
    }
    for name in adapter.limits.keys() {
        if !KNOWN_LIMITS.contains(&name.as_str()) {
            out.push(Diagnostic::err(
                "gpu.webgpu_adapter.limits",
                format!(
                    "unknown WebGPU limit '{name}'; the browser ignores it and the real value shows"
                ),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::webgpu_matches_webgl;
    use crate::domain::profile::{Profile, WebGpuAdapter};

    fn with_adapter(vendor: &str, min: Option<u32>, max: Option<u32>) -> Profile {
        let raw = include_str!("../../../../../profiles/win11_rtx3060_en-us.json");
        let mut p: Profile = serde_json::from_str(raw).expect("fixture parses");
        p.gpu.webgpu_adapter = Some(WebGpuAdapter {
            vendor: vendor.to_owned(),
            architecture: "ampere".to_owned(),
            device: String::new(),
            subgroup_min_size: min,
            subgroup_max_size: max,
            limits: indexmap::IndexMap::new(),
            excluded_features: Vec::new(),
            extra_features: Vec::new(),
            canvas_format: Some("bgra8unorm".to_owned()),
        });
        p
    }

    #[test]
    fn matching_vendor_with_subgroups_is_clean() {
        assert!(webgpu_matches_webgl(&with_adapter("nvidia", Some(32), Some(32))).is_empty());
    }

    #[test]
    fn flags_vendor_that_contradicts_webgl() {
        let diags = webgpu_matches_webgl(&with_adapter("amd", Some(64), Some(64)));
        assert!(diags.iter().any(|d| d.field == "gpu.webgpu_adapter.vendor"));
    }

    #[test]
    fn flags_unknown_limit_name() {
        let mut p = with_adapter("nvidia", Some(32), Some(32));
        if let Some(a) = p.gpu.webgpu_adapter.as_mut() {
            a.limits.insert("maxTextureSize".to_owned(), 16384);
            a.limits.insert("maxTextureDimension2D".to_owned(), 16384);
        }
        let diags = webgpu_matches_webgl(&p);
        assert_eq!(diags.len(), 1);
        assert!(diags.iter().any(|d| d.field == "gpu.webgpu_adapter.limits"));
    }

    #[test]
    fn warns_on_amd_adapter_for_linux() {
        let mut p = with_adapter("amd", Some(64), Some(64));
        p.gpu.vendor = "Google Inc. (AMD)".to_owned();
        p.identity.client_hints.platform = "Linux".to_owned();
        let diags = webgpu_matches_webgl(&p);
        assert!(
            diags
                .iter()
                .any(|d| d.field == "gpu.webgpu_adapter" && d.message.contains("Linux"))
        );
    }

    #[test]
    fn checks_canvas_format() {
        let mut p = with_adapter("nvidia", Some(32), Some(32));
        if let Some(a) = p.gpu.webgpu_adapter.as_mut() {
            a.canvas_format = Some("bgra8".to_owned());
        }
        assert!(
            webgpu_matches_webgl(&p)
                .iter()
                .any(|d| d.field == "gpu.webgpu_adapter.canvas_format")
        );
        if let Some(a) = p.gpu.webgpu_adapter.as_mut() {
            a.canvas_format = None;
        }
        assert!(
            webgpu_matches_webgl(&p)
                .iter()
                .any(|d| d.field == "gpu.webgpu_adapter.canvas_format")
        );
    }

    #[test]
    fn warns_on_each_extra_feature() {
        let mut p = with_adapter("nvidia", Some(32), Some(32));
        if let Some(a) = p.gpu.webgpu_adapter.as_mut() {
            a.extra_features = vec!["shader-f16".to_owned()];
        }
        let diags = webgpu_matches_webgl(&p);
        assert!(
            diags
                .iter()
                .any(|d| d.field == "gpu.webgpu_adapter.extra_features")
        );
    }

    #[test]
    fn flags_inverted_or_missing_subgroups() {
        let inverted = webgpu_matches_webgl(&with_adapter("nvidia", Some(64), Some(32)));
        assert!(
            inverted
                .iter()
                .any(|d| d.field == "gpu.webgpu_adapter.subgroup_min_size")
        );
        let missing = webgpu_matches_webgl(&with_adapter("nvidia", None, None));
        assert!(missing.iter().any(|d| d.field == "gpu.webgpu_adapter"));
    }
}
