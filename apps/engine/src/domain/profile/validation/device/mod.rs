mod canvas;
mod gpu;
mod hardware;
mod platform;
mod screen;
mod touch;
mod webgpu;
mod webgpu_limits;

pub(super) use canvas::canvas_noise_seed;
pub(super) use gpu::{gpu_vendor_matches_platform, webgl_renderer};
pub(super) use hardware::{
    battery_fields, device_memory, hardware_concurrency, network_fields, ram_cores_plausible,
    storage_quota,
};
pub(super) use screen::{pixel_depth, screen_dimensions};
pub(super) use touch::touch_points_match_form_factor;
pub(super) use webgpu::webgpu_matches_webgl;
