//! Audio device enumeration and VB-Cable auto-detection.

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait};
use tracing::{debug, info, warn};

/// Information about an audio device.
#[derive(Debug, Clone)]
pub struct DeviceInfo {
    /// Human-readable device name.
    pub name: String,
    /// Whether this device is a VB-Cable virtual device.
    pub is_vb_cable: bool,
    /// Whether this is the system default device.
    pub is_default: bool,
    /// Index into the device list for later retrieval.
    pub index: usize,
}

/// Enumerates all input (capture) devices available on the system.
pub fn list_input_devices() -> Result<Vec<DeviceInfo>> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();

    let mut devices = Vec::new();
    for (index, device) in host.input_devices()?.enumerate() {
        let name = device.name().unwrap_or_else(|_| format!("Unknown #{}", index));
        let is_vb_cable = is_vb_cable_name(&name);
        let is_default = name == default_name;
        debug!(name = %name, is_vb_cable, is_default, "Found input device");
        devices.push(DeviceInfo {
            name,
            is_vb_cable,
            is_default,
            index,
        });
    }
    Ok(devices)
}

/// Enumerates all output (playback) devices available on the system.
pub fn list_output_devices() -> Result<Vec<DeviceInfo>> {
    let host = cpal::default_host();
    let default_name = host
        .default_output_device()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();

    let mut devices = Vec::new();
    for (index, device) in host.output_devices()?.enumerate() {
        let name = device.name().unwrap_or_else(|_| format!("Unknown #{}", index));
        let is_vb_cable = is_vb_cable_name(&name);
        let is_default = name == default_name;
        debug!(name = %name, is_vb_cable, is_default, "Found output device");
        devices.push(DeviceInfo {
            name,
            is_vb_cable,
            is_default,
            index,
        });
    }
    Ok(devices)
}

/// Auto-detect the VB-Cable output device ("CABLE Output") for capture.
/// This is the device we read Discord's audio from.
pub fn find_vb_cable_input() -> Result<Option<cpal::Device>> {
    let host = cpal::default_host();
    for device in host.input_devices()? {
        if let Ok(name) = device.name() {
            if is_vb_cable_output(&name) {
                info!(name = %name, "Auto-detected VB-Cable input (CABLE Output)");
                return Ok(Some(device));
            }
        }
    }
    warn!("VB-Cable input device not found. Is VB-Cable installed?");
    Ok(None)
}

/// Get an input device by name.
pub fn get_input_device_by_name(target: &str) -> Result<Option<cpal::Device>> {
    let host = cpal::default_host();
    for device in host.input_devices()? {
        if let Ok(name) = device.name() {
            if name == target {
                return Ok(Some(device));
            }
        }
    }
    Ok(None)
}

/// Get an output device by name.
pub fn get_output_device_by_name(target: &str) -> Result<Option<cpal::Device>> {
    let host = cpal::default_host();
    for device in host.output_devices()? {
        if let Ok(name) = device.name() {
            if name == target {
                return Ok(Some(device));
            }
        }
    }
    Ok(None)
}

/// Get the default output device (real speakers/headphones).
pub fn get_default_output_device() -> Result<cpal::Device> {
    let host = cpal::default_host();
    host.default_output_device()
        .context("No default output device found")
}

/// Get the default input device.
pub fn get_default_input_device() -> Result<cpal::Device> {
    let host = cpal::default_host();
    host.default_input_device()
        .context("No default input device found")
}

/// Check if a device name refers to any VB-Cable device.
fn is_vb_cable_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("cable") && (lower.contains("vb") || lower.contains("virtual"))
        || lower.contains("vb-audio")
        || lower.contains("cable input")
        || lower.contains("cable output")
}

/// Check if a device name is specifically "CABLE Output" — the capture side.
/// When Discord sends audio to "CABLE Input" (virtual speaker), it appears
/// as "CABLE Output" (virtual mic) for us to capture.
fn is_vb_cable_output(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("cable output")
}
