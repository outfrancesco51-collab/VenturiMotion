use super::*;

fn info(backend: wgpu::Backend, device_type: wgpu::DeviceType) -> wgpu::AdapterInfo {
    let mut info = wgpu::AdapterInfo::new(device_type, backend);
    info.name = "test adapter".to_owned();
    info
}

#[test]
fn discrete_beats_integrated_and_software() {
    let high = wgpu::PowerPreference::HighPerformance;
    let discrete = score(
        &info(wgpu::Backend::Vulkan, wgpu::DeviceType::DiscreteGpu),
        true,
        16384,
        high,
    );
    let integrated = score(
        &info(wgpu::Backend::Dx12, wgpu::DeviceType::IntegratedGpu),
        true,
        16384,
        high,
    );
    let software = score(
        &info(wgpu::Backend::Dx12, wgpu::DeviceType::Cpu),
        true,
        8192,
        high,
    );
    assert!(discrete > integrated && integrated > software);
}

#[test]
fn low_power_prefers_integrated() {
    let low = wgpu::PowerPreference::LowPower;
    let discrete = score(
        &info(wgpu::Backend::Vulkan, wgpu::DeviceType::DiscreteGpu),
        true,
        16384,
        low,
    );
    let integrated = score(
        &info(wgpu::Backend::Vulkan, wgpu::DeviceType::IntegratedGpu),
        true,
        16384,
        low,
    );
    assert!(integrated > discrete);
}

#[test]
fn surface_unsupported_is_excluded() {
    let s = score(
        &info(wgpu::Backend::Dx12, wgpu::DeviceType::DiscreteGpu),
        false,
        16384,
        wgpu::PowerPreference::HighPerformance,
    );
    assert_eq!(s, i64::MIN / 2);
}

#[test]
fn describe_flags_software() {
    let text = describe(&info(wgpu::Backend::Vulkan, wgpu::DeviceType::Cpu), 8192);
    assert!(text.contains("SOFTWARE"), "{text}");
    let text = describe(
        &info(wgpu::Backend::Dx12, wgpu::DeviceType::DiscreteGpu),
        16384,
    );
    assert!(
        text.contains("Dx12") && !text.contains("SOFTWARE"),
        "{text}"
    );
}

#[test]
fn env_parsers_reject_garbage() {
    assert_eq!(parse_backend("dx12"), Some(wgpu::Backend::Dx12));
    assert_eq!(parse_backend("opengl"), Some(wgpu::Backend::Gl));
    assert_eq!(parse_backend("cuda"), None);
    assert_eq!(parse_present("mailbox"), Some(wgpu::PresentMode::Mailbox));
    assert_eq!(parse_present("banana"), None);
}
