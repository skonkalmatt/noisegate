//! NoiseGate — Real-time audio output filter for mouth/chewing noise.
//!
//! Entry point that:
//! 1. Initializes logging
//! 2. Loads settings
//! 3. Sets up audio devices
//! 4. Starts the processing pipeline
//! 5. Launches the GUI

use anyhow::{Context, Result};
use cpal::traits::DeviceTrait;
use ng_app::{NoiseGateApp, Settings};
use ng_audio::device;
use ng_audio::ringbuffer::create_ring_buffer;
use ng_audio::RING_BUFFER_CAPACITY;
use ng_dsp::processor::AudioProcessor;
use ng_pipeline::{Pipeline, PipelineControl};
use tracing::{info, warn};

fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    info!("NoiseGate v{} starting", env!("CARGO_PKG_VERSION"));

    // Load settings
    let settings = Settings::load().unwrap_or_else(|e| {
        warn!("Failed to load settings: {e}. Using defaults.");
        Settings::default()
    });

    // Initialize pipeline control
    let control = PipelineControl::new();
    control.set_mode(settings.mode_as_u32());
    control.set_strength(settings.filter_strength);
    control.set_enabled(settings.filter_enabled);

    // Set up audio devices
    let input_device = resolve_input_device(&settings)?;
    let output_device = resolve_output_device(&settings)?;

    // Create ring buffers for capture → processing and processing → playback
    let (capture_producer, capture_consumer) = create_ring_buffer(RING_BUFFER_CAPACITY);
    let (playback_producer, playback_consumer) = create_ring_buffer(RING_BUFFER_CAPACITY);

    // Start capture stream
    let capture_config = ng_audio::capture::CaptureConfig {
        sample_rate: ng_audio::SAMPLE_RATE,
        channels: 1,
    };
    let _capture = ng_audio::capture::start_capture(&input_device, capture_config, capture_producer)
        .context("Failed to start audio capture")?;
    info!(
        "Capture started: {}",
        input_device.name().unwrap_or_default()
    );

    // Start playback stream
    let playback_config = ng_audio::playback::PlaybackConfig {
        sample_rate: ng_audio::SAMPLE_RATE,
        channels: 2,
    };
    let _playback =
        ng_audio::playback::start_playback(&output_device, playback_config, playback_consumer)
            .context("Failed to start audio playback")?;
    info!(
        "Playback started: {}",
        output_device.name().unwrap_or_default()
    );

    // Create audio processor
    // Start in passthrough mode; DeepFilter mode is activated when models are loaded
    let processor = AudioProcessor::new_passthrough();
    info!("Audio processor created (passthrough mode)");

    // Start the processing pipeline
    let pipeline = Pipeline::start(capture_consumer, playback_producer, processor, control.clone())
        .context("Failed to start processing pipeline")?;
    info!("Processing pipeline started");

    // Launch GUI
    let app = NoiseGateApp::new(control.clone(), settings);
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([480.0, 600.0])
            .with_min_inner_size([400.0, 500.0])
            .with_title("NoiseGate"),
        ..Default::default()
    };

    info!("Launching GUI");
    eframe::run_native(
        "NoiseGate",
        native_options,
        Box::new(|_cc| Ok(Box::new(app))),
    )
    .map_err(|e| anyhow::anyhow!("GUI error: {e}"))?;

    // Clean shutdown
    info!("Shutting down...");
    pipeline.stop();
    info!("NoiseGate stopped");

    Ok(())
}

/// Resolve the input device from settings or auto-detect VB-Cable.
fn resolve_input_device(settings: &Settings) -> Result<cpal::Device> {
    // Try configured device first
    if let Some(ref name) = settings.input_device {
        if let Ok(Some(dev)) = device::get_input_device_by_name(name) {
            info!("Using configured input device: {name}");
            return Ok(dev);
        }
        warn!("Configured input device '{name}' not found");
    }

    // Auto-detect VB-Cable
    if let Ok(Some(dev)) = device::find_vb_cable_input() {
        return Ok(dev);
    }

    // Fall back to default input
    warn!("VB-Cable not found. Using default input device.");
    device::get_default_input_device()
}

/// Resolve the output device from settings or use system default.
fn resolve_output_device(settings: &Settings) -> Result<cpal::Device> {
    // Try configured device first
    if let Some(ref name) = settings.output_device {
        if let Ok(Some(dev)) = device::get_output_device_by_name(name) {
            info!("Using configured output device: {name}");
            return Ok(dev);
        }
        warn!("Configured output device '{name}' not found");
    }

    // Use system default (should be real speakers/headphones)
    device::get_default_output_device()
}
