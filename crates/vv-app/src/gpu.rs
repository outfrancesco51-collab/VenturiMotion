//! Explicit wgpu adapter choice: the discrete GPU first (compositing is
//! the hot path), then the platform's best backend — DX12, Vulkan, GL on
//! Windows; Vulkan, GL on Linux; Metal, GL on macOS. Software adapters
//! (WARP, lavapipe) are last, never silently preferred.
//!
//! Overrides, read once at startup: `VV_WGPU_BACKEND=dx12|vulkan|gl|metal`,
//! `VV_WGPU_POWER=high|low`, `VV_WGPU_PRESENT=auto-vsync|fifo|mailbox|
//! immediate|auto-no-vsync`, `VV_WGPU_MSAA=0|2|4|8`,
//! `VV_WGPU_FRAME_LATENCY=1|2|3`. Invalid values are reported and ignored.

use eframe::wgpu;

#[derive(Clone, Copy, Debug)]
pub(crate) struct GpuPrefs {
    pub backend: Option<wgpu::Backend>,
    pub power: wgpu::PowerPreference,
    pub present: wgpu::PresentMode,
    pub frame_latency: u32,
    pub msaa: u16,
}

impl GpuPrefs {
    pub(crate) fn from_env() -> Self {
        Self {
            backend: env_choice("VV_WGPU_BACKEND", parse_backend),
            power: env_choice("VV_WGPU_POWER", parse_power)
                .or_else(wgpu::PowerPreference::from_env)
                .unwrap_or(wgpu::PowerPreference::HighPerformance),
            present: env_choice("VV_WGPU_PRESENT", parse_present)
                .unwrap_or(wgpu::PresentMode::AutoVsync),
            frame_latency: env_choice("VV_WGPU_FRAME_LATENCY", |v| {
                v.parse::<u32>().ok().filter(|n| (1..=3).contains(n))
            })
            .unwrap_or(1),
            msaa: env_choice("VV_WGPU_MSAA", |v| {
                v.parse::<u16>().ok().filter(|n| matches!(n, 0 | 2 | 4 | 8))
            })
            .unwrap_or(4),
        }
    }

    /// Backends the instance may enumerate: an explicit choice wins, then
    /// wgpu's own `WGPU_BACKEND`, then every backend this platform has.
    pub(crate) fn backends(&self) -> wgpu::Backends {
        if let Some(backend) = self.backend {
            return backend.into();
        }
        if let Some(backends) = wgpu::Backends::from_env() {
            return backends;
        }
        if cfg!(target_os = "windows") {
            wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::GL
        } else if cfg!(target_os = "macos") {
            wgpu::Backends::METAL | wgpu::Backends::GL
        } else {
            wgpu::Backends::VULKAN | wgpu::Backends::GL
        }
    }

    /// The Vulkan zero-copy preview device bypasses adapter selection, so
    /// an explicit non-Vulkan backend (or low power) must skip it.
    pub(crate) fn allows_zero_copy(&self) -> bool {
        matches!(self.backend, None | Some(wgpu::Backend::Vulkan))
            && self.power == wgpu::PowerPreference::HighPerformance
    }

    pub(crate) fn selector(&self) -> eframe::egui_wgpu::NativeAdapterSelectorMethod {
        let power = self.power;
        std::sync::Arc::new(move |adapters, surface| {
            let mut best: Option<(i64, &wgpu::Adapter)> = None;
            for adapter in adapters {
                let info = adapter.get_info();
                let surface_ok = surface.is_none_or(|s| adapter.is_surface_supported(s));
                let score = score(
                    &info,
                    surface_ok,
                    adapter.limits().max_texture_dimension_2d,
                    power,
                );
                eprintln!(
                    "vv-app gpu candidate: {} (score {score})",
                    describe(&info, adapter.limits().max_texture_dimension_2d)
                );
                if best.is_none_or(|(best_score, _)| score > best_score) {
                    best = Some((score, adapter));
                }
            }
            match best {
                Some((score, adapter)) if score > i64::MIN / 2 => Ok(adapter.clone()),
                _ => Err("no wgpu adapter can present to this window; \
                          try VV_WGPU_BACKEND=vulkan or VV_WGPU_BACKEND=gl"
                    .to_owned()),
            }
        })
    }
}

fn env_choice<T>(name: &str, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    let value = std::env::var(name).ok()?;
    let parsed = parse(value.trim().to_ascii_lowercase().as_str());
    if parsed.is_none() {
        eprintln!("vv-app: ignoring invalid {name}={value:?}");
    }
    parsed
}

fn parse_backend(value: &str) -> Option<wgpu::Backend> {
    match value {
        "dx12" | "d3d12" => Some(wgpu::Backend::Dx12),
        "vulkan" => Some(wgpu::Backend::Vulkan),
        "gl" | "opengl" | "gles" => Some(wgpu::Backend::Gl),
        "metal" => Some(wgpu::Backend::Metal),
        _ => None,
    }
}

fn parse_power(value: &str) -> Option<wgpu::PowerPreference> {
    match value {
        "high" | "high-performance" => Some(wgpu::PowerPreference::HighPerformance),
        "low" | "low-power" => Some(wgpu::PowerPreference::LowPower),
        _ => None,
    }
}

fn parse_present(value: &str) -> Option<wgpu::PresentMode> {
    // Mailbox/Immediate are opt-in: without surface capabilities in hand,
    // forcing one the surface lacks would fail surface configuration.
    // AutoVsync always resolves (Fifo is guaranteed).
    match value {
        "auto-vsync" | "vsync" => Some(wgpu::PresentMode::AutoVsync),
        "fifo" => Some(wgpu::PresentMode::Fifo),
        "mailbox" => Some(wgpu::PresentMode::Mailbox),
        "immediate" => Some(wgpu::PresentMode::Immediate),
        "auto-no-vsync" => Some(wgpu::PresentMode::AutoNoVsync),
        _ => None,
    }
}

/// Higher is better. Device class dominates backend: a discrete GPU over
/// Vulkan composites faster than an integrated one over DX12.
fn score(
    info: &wgpu::AdapterInfo,
    surface_ok: bool,
    max_texture_dimension_2d: u32,
    power: wgpu::PowerPreference,
) -> i64 {
    if !surface_ok {
        return i64::MIN / 2;
    }
    let device = match (power, info.device_type) {
        (wgpu::PowerPreference::LowPower, wgpu::DeviceType::IntegratedGpu) => 400,
        (wgpu::PowerPreference::LowPower, wgpu::DeviceType::DiscreteGpu) => 300,
        (_, wgpu::DeviceType::DiscreteGpu) => 400,
        (_, wgpu::DeviceType::IntegratedGpu) => 300,
        (_, wgpu::DeviceType::VirtualGpu) => 200,
        (_, wgpu::DeviceType::Other) => 100,
        // WARP / lavapipe / llvmpipe: works, but it is not acceleration.
        (_, wgpu::DeviceType::Cpu) => 0,
    };
    let backend = backend_rank(info.backend);
    // 4K timelines need 8192 textures ideally; never exclude, only prefer.
    let texture = i64::from(max_texture_dimension_2d.min(16384)) / 1024;
    device * 100 + backend * 10 + texture
}

fn backend_rank(backend: wgpu::Backend) -> i64 {
    let order: &[wgpu::Backend] = if cfg!(target_os = "windows") {
        &[
            wgpu::Backend::Dx12,
            wgpu::Backend::Vulkan,
            wgpu::Backend::Gl,
        ]
    } else if cfg!(target_os = "macos") {
        &[wgpu::Backend::Metal, wgpu::Backend::Gl]
    } else {
        &[wgpu::Backend::Vulkan, wgpu::Backend::Gl]
    };
    order
        .iter()
        .position(|b| *b == backend)
        .map_or(0, |i| (order.len() - i) as i64)
}

/// One line for the startup log and the About box, so it is always clear
/// whether compositing runs on the discrete GPU or on software.
pub(crate) fn describe(info: &wgpu::AdapterInfo, max_texture_dimension_2d: u32) -> String {
    let software = if info.device_type == wgpu::DeviceType::Cpu {
        ", SOFTWARE adapter (no hardware acceleration)"
    } else {
        ""
    };
    let driver = match (info.driver.is_empty(), info.driver_info.is_empty()) {
        (false, false) => format!(", driver {} {}", info.driver, info.driver_info),
        (false, true) => format!(", driver {}", info.driver),
        _ => String::new(),
    };
    format!(
        "{} — {:?}, {:?}{driver}, max texture {max_texture_dimension_2d}{software}",
        info.name, info.backend, info.device_type
    )
}

#[cfg(test)]
#[path = "tests/gpu.rs"]
mod tests;
