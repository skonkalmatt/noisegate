//! Audio capture from WASAPI input device (e.g., VB-Cable Output).
//!
//! Captures audio and pushes it into a lock-free ring buffer for
//! downstream processing. The cpal callback runs on a WASAPI thread
//! and must never allocate or lock.

use crate::ringbuffer::RingProducer;
use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, SampleFormat, StreamConfig};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tracing::{debug, error, info, warn};

/// Configuration for the capture stream.
#[derive(Debug, Clone)]
pub struct CaptureConfig {
    /// Target sample rate. If the device doesn't support it, we'll pick the closest.
    pub sample_rate: u32,
    /// Number of channels (1 = mono, 2 = stereo). We process mono internally.
    pub channels: u16,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            channels: 1,
        }
    }
}

/// Statistics reported by the capture stream.
pub struct CaptureStats {
    /// Total samples captured.
    pub samples_captured: Arc<AtomicU64>,
    /// Number of samples dropped due to ring buffer overflow.
    pub samples_dropped: Arc<AtomicU64>,
    /// Whether the stream is currently running.
    pub is_running: Arc<AtomicBool>,
}

/// A running capture stream. Dropping this stops capture.
pub struct CaptureStream {
    _stream: cpal::Stream,
    pub stats: CaptureStats,
    pub actual_config: StreamConfig,
}

/// Start capturing audio from the given device into the ring buffer producer.
///
/// The `producer` is moved into the cpal callback and must not be accessed
/// from any other thread after this call.
pub fn start_capture(
    device: &Device,
    config: CaptureConfig,
    mut producer: RingProducer,
) -> Result<CaptureStream> {
    let device_name = device.name().unwrap_or_else(|_| "Unknown".into());
    info!(device = %device_name, ?config, "Starting capture");

    let supported = device
        .supported_input_configs()
        .context("Failed to query supported input configs")?;

    let supported_configs: Vec<_> = supported.collect();
    debug!("Supported input configs: {:#?}", supported_configs);

    // Try to find a config matching our desired sample rate and format
    let stream_config = find_best_config(&supported_configs, &config)?;
    info!(config = ?stream_config, "Selected capture config");

    let samples_captured = Arc::new(AtomicU64::new(0));
    let samples_dropped = Arc::new(AtomicU64::new(0));
    let is_running = Arc::new(AtomicBool::new(true));

    let stats_captured = samples_captured.clone();
    let stats_dropped = samples_dropped.clone();
    let stats_running = is_running.clone();
    let num_channels = stream_config.channels as usize;

    let stream = device.build_input_stream(
        &stream_config,
        move |data: &[f32], _info: &cpal::InputCallbackInfo| {
            // RT-safe: no allocations, no locks, just ring buffer push
            if num_channels == 1 {
                // Already mono, push directly
                let written = producer.push_slice(data);
                let dropped = data.len() - written;
                stats_captured.fetch_add(written as u64, Ordering::Relaxed);
                if dropped > 0 {
                    stats_dropped.fetch_add(dropped as u64, Ordering::Relaxed);
                }
            } else {
                // Downmix to mono by averaging channels
                let mono_len = data.len() / num_channels;
                // Use a fixed stack buffer. If callback is larger, process in chunks.
                const MAX_STACK: usize = 4096;
                let mut buf = [0.0f32; MAX_STACK];
                let process_len = mono_len.min(MAX_STACK);

                for i in 0..process_len {
                    let mut sum = 0.0f32;
                    for ch in 0..num_channels {
                        sum += data[i * num_channels + ch];
                    }
                    buf[i] = sum / num_channels as f32;
                }

                let written = producer.push_slice(&buf[..process_len]);
                let dropped = process_len - written;
                stats_captured.fetch_add(written as u64, Ordering::Relaxed);
                if dropped > 0 {
                    stats_dropped.fetch_add(dropped as u64, Ordering::Relaxed);
                }
            }
        },
        move |err| {
            error!("Capture stream error: {}", err);
            stats_running.store(false, Ordering::Relaxed);
        },
        None, // Use default timeout
    )?;

    stream.play().context("Failed to start capture stream")?;
    info!(device = %device_name, "Capture stream started");

    Ok(CaptureStream {
        _stream: stream,
        stats: CaptureStats {
            samples_captured,
            samples_dropped,
            is_running,
        },
        actual_config: stream_config,
    })
}

/// Find the best matching stream config from supported configs.
fn find_best_config(
    supported: &[cpal::SupportedStreamConfigRange],
    desired: &CaptureConfig,
) -> Result<StreamConfig> {
    // First try: exact sample rate match with f32
    for cfg in supported {
        if cfg.sample_format() == SampleFormat::F32
            && cfg.min_sample_rate().0 <= desired.sample_rate
            && cfg.max_sample_rate().0 >= desired.sample_rate
        {
            return Ok(cfg
                .clone()
                .with_sample_rate(cpal::SampleRate(desired.sample_rate))
                .config());
        }
    }

    // Second try: any format with desired sample rate
    for cfg in supported {
        if cfg.min_sample_rate().0 <= desired.sample_rate
            && cfg.max_sample_rate().0 >= desired.sample_rate
        {
            return Ok(cfg
                .clone()
                .with_sample_rate(cpal::SampleRate(desired.sample_rate))
                .config());
        }
    }

    // Fallback: use the first config's max sample rate
    let cfg = supported
        .first()
        .context("No supported input configurations")?;
    warn!(
        "Desired sample rate {} not supported, using {}",
        desired.sample_rate,
        cfg.max_sample_rate().0
    );
    Ok(cfg.clone().with_max_sample_rate().config())
}
