//! Real-time processing pipeline.
//!
//! Runs a dedicated thread that:
//! 1. Reads audio from the capture ring buffer
//! 2. Accumulates into hop-sized chunks
//! 3. Processes through STFT + DeepFilterNet3
//! 4. Writes results to the playback ring buffer
//!
//! The thread is set to THREAD_PRIORITY_TIME_CRITICAL on Windows
//! for minimal scheduling jitter.

use crate::control::PipelineControl;
use ng_audio::ringbuffer::{RingConsumer, RingProducer};
use ng_dsp::processor::{AudioProcessor, ProcessingMode};
use ng_dsp::HOP_SIZE;

use anyhow::Result;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tracing::{error, info};

/// The processing pipeline that connects audio I/O to DSP.
pub struct Pipeline {
    thread_handle: Option<JoinHandle<()>>,
    control: PipelineControl,
}

impl Pipeline {
    /// Start the processing pipeline.
    ///
    /// `capture_consumer`: reads captured audio from VB-Cable
    /// `playback_producer`: writes processed audio to speakers
    /// `processor`: the audio processor (passthrough or DeepFilter)
    /// `control`: shared atomic control state
    pub fn start(
        capture_consumer: RingConsumer,
        playback_producer: RingProducer,
        processor: AudioProcessor,
        control: PipelineControl,
    ) -> Result<Self> {
        let thread_control = control.clone();

        let handle = thread::Builder::new()
            .name("noisegate-process".into())
            .spawn(move || {
                processing_thread(capture_consumer, playback_producer, processor, thread_control);
            })?;

        info!("Processing pipeline started");

        Ok(Self {
            thread_handle: Some(handle),
            control,
        })
    }

    /// Get a clone of the pipeline control for GUI interaction.
    pub fn control(&self) -> PipelineControl {
        self.control.clone()
    }

    /// Request shutdown and wait for the processing thread to finish.
    pub fn stop(mut self) {
        self.control.request_shutdown();
        if let Some(handle) = self.thread_handle.take() {
            info!("Waiting for processing thread to stop...");
            let _ = handle.join();
            info!("Processing thread stopped");
        }
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.control.request_shutdown();
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }
}

/// The main processing thread function.
fn processing_thread(
    mut consumer: RingConsumer,
    mut producer: RingProducer,
    mut processor: AudioProcessor,
    control: PipelineControl,
) {
    // Set high thread priority on Windows
    #[cfg(windows)]
    set_thread_priority();

    control.set_running(true);

    // Input accumulation buffer — we accumulate samples until we have a full hop
    let mut input_accum = vec![0.0f32; HOP_SIZE];
    let mut accum_pos = 0usize;

    // Output buffer for one processed hop
    let mut output_hop = vec![0.0f32; HOP_SIZE];

    info!(
        "Processing thread running (hop_size={}, mode={:?})",
        HOP_SIZE,
        processor.mode()
    );

    loop {
        if control.should_shutdown() {
            break;
        }

        // Update processing mode from control
        let mode = match control.mode() {
            0 => ProcessingMode::Bypass,
            1 => ProcessingMode::StftOnly,
            _ => {
                if processor.has_inference() {
                    ProcessingMode::DeepFilter
                } else {
                    ProcessingMode::StftOnly
                }
            }
        };
        processor.set_mode(mode);

        // Update strength
        if control.is_enabled() {
            processor.set_strength(control.strength());
        } else {
            processor.set_strength(0.0); // Effectively bypass
        }

        // Read available samples from capture ring buffer
        let available = consumer.available();

        if available == 0 {
            // No data available — sleep briefly to avoid busy-spinning
            // 500µs is short enough to not add meaningful latency
            thread::sleep(Duration::from_micros(500));
            continue;
        }

        // Read into accumulation buffer
        let needed = HOP_SIZE - accum_pos;
        let to_read = needed.min(available);

        // Read directly into the accumulation buffer at current position
        let read = consumer.pop_slice(&mut input_accum[accum_pos..accum_pos + to_read]);
        accum_pos += read;

        // If we have a full hop, process it
        if accum_pos >= HOP_SIZE {
            let start = Instant::now();

            match processor.process_hop(&input_accum, &mut output_hop) {
                Ok(()) => {
                    // Write processed audio to playback ring buffer
                    let written = producer.push_slice(&output_hop);
                    if written < HOP_SIZE {
                        control.increment_overruns();
                    }
                }
                Err(e) => {
                    error!("Processing error: {e}. Passing through unprocessed audio.");
                    // On error, pass through the original audio
                    let written = producer.push_slice(&input_accum);
                    if written < HOP_SIZE {
                        control.increment_overruns();
                    }
                }
            }

            let elapsed_us = start.elapsed().as_micros() as u64;
            control.report_latency(elapsed_us);
            control.increment_frames();

            // Reset accumulation
            accum_pos = 0;
        }
    }

    control.set_running(false);
    info!("Processing thread exiting");
}

/// Set the current thread to TIME_CRITICAL priority on Windows.
/// This minimizes scheduling jitter for real-time audio processing.
#[cfg(windows)]
fn set_thread_priority() {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
    };

    unsafe {
        let thread = GetCurrentThread();
        match SetThreadPriority(thread, THREAD_PRIORITY_TIME_CRITICAL) {
            Ok(()) => info!("Thread priority set to TIME_CRITICAL"),
            Err(e) => warn!("Failed to set thread priority: {e}. Audio may have jitter."),
        }
    }
}
