use super::*;

fn gpu(name: &str, vendor: u32, device_type: wgpu::DeviceType) -> wgpu::AdapterInfo {
    wgpu::AdapterInfo {
        name: name.into(),
        vendor,
        ..wgpu::AdapterInfo::new(device_type, wgpu::Backend::Vulkan)
    }
}

fn intel() -> wgpu::AdapterInfo {
    gpu(
        "Intel(R) UHD Graphics 620",
        0x8086,
        wgpu::DeviceType::IntegratedGpu,
    )
}

fn nvidia() -> wgpu::AdapterInfo {
    gpu(
        "NVIDIA GeForce RTX 2070 SUPER",
        NVIDIA_VENDOR_ID,
        wgpu::DeviceType::DiscreteGpu,
    )
}

fn lavapipe() -> wgpu::AdapterInfo {
    gpu(
        "llvmpipe (LLVM 20.1.8, 256 bits)",
        0x10005,
        wgpu::DeviceType::Cpu,
    )
}

fn vulkan(gpu: &wgpu::AdapterInfo) -> HwDevice {
    HwDevice::Vulkan(Some(gpu.name.clone()))
}

#[test]
fn auto_on_a_hybrid_laptop_decodes_on_the_integrated_gpu() {
    // Integrated first, discrete Vulkan and NVDEC behind it: when the
    // integrated GPU cannot decode (Intel on Windows), `created` drops it
    // and Auto lands on the discrete GPU instead of the CPU.
    let devices = resolve(
        HwDecodeMode::Auto,
        &[nvidia(), intel(), lavapipe()],
        false,
        true,
    );
    assert_eq!(
        devices,
        [vulkan(&intel()), vulkan(&nvidia()), HwDevice::Cuda]
    );
}

#[test]
fn auto_on_a_hybrid_without_nvidia_falls_back_to_the_discrete_gpu() {
    let amd = gpu("AMD Radeon RX 7600M", 0x1002, wgpu::DeviceType::DiscreteGpu);
    let devices = resolve(HwDecodeMode::Auto, &[intel(), amd.clone()], false, false);
    assert_eq!(devices, [vulkan(&intel()), vulkan(&amd)]);
}

#[test]
fn auto_on_an_nvidia_desktop_prefers_vulkan_then_nvdec() {
    let devices = resolve(HwDecodeMode::Auto, &[lavapipe(), nvidia()], false, true);
    assert_eq!(devices, [vulkan(&nvidia()), HwDevice::Cuda]);
}

#[test]
fn auto_without_nvidia_goes_through_vulkan_only() {
    let amd = gpu(
        "AMD Radeon RX 7600 (RADV NAVI33)",
        0x1002,
        wgpu::DeviceType::DiscreteGpu,
    );
    let devices = resolve(HwDecodeMode::Auto, std::slice::from_ref(&amd), false, false);
    assert_eq!(devices, [vulkan(&amd)]);
}

#[test]
fn a_software_vulkan_driver_is_never_a_decoder() {
    assert!(resolve(HwDecodeMode::Auto, &[lavapipe()], false, false).is_empty());
    assert!(resolve(HwDecodeMode::Vulkan, &[lavapipe()], false, false).is_empty());
}

#[test]
fn explicit_choices_override_the_hybrid_rule() {
    let gpus = [intel(), nvidia()];
    assert_eq!(
        resolve(HwDecodeMode::Nvdec, &gpus, false, true),
        [HwDevice::Cuda]
    );
    assert_eq!(
        resolve(HwDecodeMode::Vulkan, &gpus, false, true),
        [vulkan(&nvidia())]
    );
    assert!(resolve(HwDecodeMode::Off, &gpus, false, true).is_empty());
}

#[test]
fn zero_copy_never_hands_the_ui_to_the_integrated_gpu_of_a_hybrid() {
    // Auto decodes on the Intel GPU first; the UI must stay with the
    // normal selector (discrete GPU), not follow the decoder.
    let gpus = [intel(), nvidia()];
    assert_eq!(zero_copy_target(HwDecodeMode::Auto, &gpus, false), None);
    // Explicit Vulkan decodes on the discrete GPU: zero-copy may share it.
    assert_eq!(
        zero_copy_target(HwDecodeMode::Vulkan, &gpus, false),
        Some(nvidia().name)
    );
    assert_eq!(zero_copy_target(HwDecodeMode::Off, &gpus, false), None);
    assert_eq!(zero_copy_target(HwDecodeMode::Nvdec, &gpus, false), None);
}

#[test]
fn zero_copy_on_a_single_gpu_machine_uses_that_gpu() {
    assert_eq!(
        zero_copy_target(HwDecodeMode::Auto, &[intel()], false),
        Some(intel().name)
    );
    assert_eq!(
        zero_copy_target(HwDecodeMode::Auto, &[nvidia()], false),
        Some(nvidia().name)
    );
    assert_eq!(
        zero_copy_target(HwDecodeMode::Auto, &[lavapipe()], false),
        None
    );
    assert_eq!(zero_copy_target(HwDecodeMode::Auto, &[], false), None);
}

#[test]
fn auto_keeps_nvdec_when_vulkan_cannot_see_the_nvidia_gpu() {
    // Windows hybrid where Vulkan enumerates only the Intel GPU: Auto
    // must still fall back to NVDEC, and zero-copy must not hand the UI
    // to the integrated GPU while the discrete one exists on DX12.
    let devices = resolve(HwDecodeMode::Auto, &[intel()], false, true);
    assert_eq!(devices, [vulkan(&intel()), HwDevice::Cuda]);
    assert_eq!(zero_copy_target(HwDecodeMode::Auto, &[intel()], true), None);
}

#[test]
fn macos_decodes_on_videotoolbox_unless_off() {
    assert_eq!(
        resolve(HwDecodeMode::Auto, &[], true, false),
        [HwDevice::VideoToolbox]
    );
    assert!(resolve(HwDecodeMode::Off, &[], true, false).is_empty());
}

#[test]
fn modes_round_trip_through_their_ids() {
    for mode in [
        HwDecodeMode::Auto,
        HwDecodeMode::Off,
        HwDecodeMode::Nvdec,
        HwDecodeMode::Vulkan,
    ] {
        assert_eq!(HwDecodeMode::from_id(mode.id()), Some(mode));
    }
}

#[test]
fn device_labels_name_the_backend_and_the_gpu() {
    assert_eq!(device_label(&HwDevice::VideoToolbox), "VideoToolbox");
    assert_eq!(device_label(&HwDevice::Cuda), "NVDEC");
    assert_eq!(
        device_label(&vulkan(&intel())),
        "Vulkan, Intel(R) UHD Graphics 620"
    );
}
