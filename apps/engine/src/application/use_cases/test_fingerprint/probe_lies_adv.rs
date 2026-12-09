use super::probe::{ProbeDef, simple};

pub(super) fn advanced_lie_probes() -> Vec<ProbeDef> {
    vec![
        simple(
            "matchmedia_instanceof",
            "String(matchMedia('(prefers-color-scheme: light)') instanceof MediaQueryList)",
            "true",
        ),
        simple(
            "lie_bcr_native_tostring",
            "String(Function.prototype.toString.call(Element.prototype.getBoundingClientRect).includes('[native code]'))",
            "true",
        ),
        simple(
            "lie_intl_native_tostring",
            "String(Function.prototype.toString.call(Intl.DateTimeFormat).includes('[native code]'))",
            "true",
        ),
        simple(
            "lie_getter_history_len",
            "(()=>{const d=Object.getOwnPropertyDescriptor(History.prototype,'length');return String(!!d&&!!d.get&&Function.prototype.toString.call(d.get).includes('[native code]'));})()",
            "true",
        ),
        simple(
            "lie_getter_visibility",
            "(()=>{const d=Object.getOwnPropertyDescriptor(Document.prototype,'visibilityState');return String(!!d&&!!d.get&&Function.prototype.toString.call(d.get).includes('[native code]'));})()",
            "true",
        ),
        simple(
            "lie_error_stack_native",
            "(()=>{const d=Object.getOwnPropertyDescriptor(Error.prototype,'stack');return String(!!d&&!!d.get&&Function.prototype.toString.call(d.get).includes('[native code]'));})()",
            "true",
        ),
        simple(
            "lie_error_stack_setter",
            "(()=>{const d=Object.getOwnPropertyDescriptor(Error.prototype,'stack');return String(!!d&&!!d.set&&Function.prototype.toString.call(d.set).includes('[native code]'));})()",
            "true",
        ),
        simple(
            "iframe_device_pixel_ratio",
            "(()=>{const f=document.getElementById('f');return f?String(f.contentWindow.devicePixelRatio===window.devicePixelRatio):'skip'})()",
            "true",
        ),
        simple(
            "iframe_getter_hwc_native",
            "(()=>{const f=document.getElementById('f');if(!f)return'skip';const nv=Object.getPrototypeOf(f.contentWindow.navigator);const d=Object.getOwnPropertyDescriptor(nv,'hardwareConcurrency');return String(!!d&&!!d.get&&Function.prototype.toString.call(d.get).includes('[native code]'));})()",
            "true",
        ),
        simple(
            "iframe_getter_screen_w_native",
            "(()=>{const f=document.getElementById('f');if(!f)return'skip';const sp=Object.getPrototypeOf(f.contentWindow.screen);const d=Object.getOwnPropertyDescriptor(sp,'width');return String(!!d&&!!d.get&&Function.prototype.toString.call(d.get).includes('[native code]'));})()",
            "true",
        ),
        simple(
            "matchmedia_color_gamut_srgb",
            "String(matchMedia('(color-gamut: srgb)').matches)",
            "true",
        ),
        simple(
            "matchmedia_forced_colors_none",
            "String(matchMedia('(forced-colors: none)').matches)",
            "true",
        ),
        simple(
            "matchmedia_contrast_none",
            "String(matchMedia('(prefers-contrast: no-preference)').matches)",
            "true",
        ),
        simple(
            "matchmedia_dynamic_range",
            "String(matchMedia('(dynamic-range: standard)').matches)",
            "true",
        ),
    ]
}
