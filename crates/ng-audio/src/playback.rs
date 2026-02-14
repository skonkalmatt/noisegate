//! Audio playback to WASAPI output device (real speakers/headphones).
//!
//! Reads processed audio from a lock-free ring buffer and plays it.
//! The cpal callback runs on a WASAPI thread and must never allocate or lock.

use crate::ringbuffer::RingConsumer;
use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, SampleFormat, StreamConfig};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tracing::{debug, error, info, warn};

/// Configuration for the playback stream.
#[derive(Debug, Clone)]
pub struct PlaybackConfig {
    /// Target sample rate. Must match capture for passthrough.
    pub sample_rate: u32,
    /// Number of output channels.
    pub channels: u16,
}

impl Default for PlaybackConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            channels: 2,
        }
    }
}

/// Statistics reported by the playback stream.
pub struct PlaybackStats {
    /// Total samples played.
    pub samples_played: Arc<AtomicU64>,
    /// Number of underruns (requested more samples than available).
    pub underruns: Arc<AtomicU64>,
    /// Whether the stream is currently running.
    pub is_running: Arc<AtomicBool>,
}

/// A running playback stream. Dropping this stops playback.
pub struct PlaybackStream {
    _stream: cpal::Stream,
    pub stats: PlaybackStats,
    pub actual_config: StreamConfig,
}

/// Start playing audio from the ring buffer consumer to the given output device.
///
/// The `consumer` is moved into the cpal callback and must not be accessed
/// from any other thread after this call.
pub fn start_playback(
    device: &Device,
    config: PlaybackConfig,
    mut consumer: RingConsumer,
) -> Result<PlaybackStream> {
    let device_name = device.name().unwrap_or_else(|_| "Unknown".into());
    info!(device = %device_name, ?config, "Starting playback");

    let supported = device
        .supported_output_configs()
        .context("Failed to query supported output configs")?;

    let supported_configs: Vec<_> = supported.collect();
    debug!("Supported output configs: {:#?}", supported_configs);

    let stream_config = find_best_config(&supported_configs, &config)?;
    info!(config = ?stream_config, "Selected playback config");

    let samples_played = Arc::new(AtomicU64::new(0));
    let underruns = Arc::new(AtomicU64::new(0));
    let is_running = Arc::new(AtomicBool::new(true));

    let stats_played = samples_played.clone();
    let stats_underruns = underruns.clone();
    let stats_running = is_running.clone();
    let num_channels = stream_config.channels as usize;

    let stream = device.build_output_stream(
        &stream_config,
        move |data: &mut [f32], _info: &cpal::OutputCallbackInfo| {
            // RT-safe: no allocations, no locks, just ring buffer pop
            if num_channels == 1 {
                let read = consumer.pop_slice(data);
                // Fill remainder with silence on underrun
                if read < data.len() {
                    for sample in &mut data[read..] {
                        *sample = 0.0;
                    }
                    stats_underruns.fetch_add(1, Ordering::Relaxed);
                }
                stats_played.fetch_add(read as u64, Ordering::Relaxed);
            } else {
                // Read mono samples and upmix to output channels
                let mono_len = data.len() / num_channels;
                const MAX_STACK: usize = 4096;
                let mut buf = [0.0f32; MAX_STACK];
                let process_len = mono_len.min(MAX_STACK);

                let read = consumer.pop_slice(&mut buf[..process_len]);

                // Upmix mono to all channels (duplicate mono to each channel)
                for i in 0..process_len {
                    let sample = if i < read { buf[i] } else { 0.0 };
                    for ch in 0..num_channels {
                        data[i * num_channels + ch] = sample;
                    }
                }

                if read < process_len {
                    stats_underruns.fetch_add(1, Ordering::Relaxed);
                }
                stats_played.fetch_add(read as u64, Ordering::Relaxed);
            }
        },
        move |err| {
            error!("Playback stream error: {}", err);
            stats_running.store(false, Ordering::Relaxed);
        },
        None,
    )?;

    stream.play().context("Failed to start playback stream")?;
    info!(device = %device_name, "Playback stream started");

    Ok(PlaybackStream {
        _stream: stream,
        stats: PlaybackStats {
            samples_played,
            underruns,
            is_running,
        },
        actual_config: stream_config,
    })
}

/// Find the best matching stream config from supported configs.
fn find_best_config(
    supported: &[cpal::SupportedStreamConfigRange],
    desired: &PlaybackConfig,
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

    // Fallback
    let cfg = supported
        .first()
        .context("No supported output configurations")?;
    warn!(
        "Desired sample rate {} not supported, using {}",
        desired.sample_rate,
        cfg.max_sample_rate().0
    );
    Ok(cfg.clone().with_max_sample_rate().config())
}
