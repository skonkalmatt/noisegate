//! Top-level audio processor: hop in → hop out.
//!
//! This module ties together STFT analysis, DeepFilterNet3 inference,
//! and STFT synthesis into a single `process_hop()` call.
//!
//! It also supports a passthrough mode (bypass) and filter strength
//! blending for smooth transitions.

use crate::deepfilter::DeepFilterInference;
use crate::stft::{StftAnalysis, StftSynthesis, HOP_SIZE, N_FREQS};
use anyhow::Result;
use rustfft::num_complex::Complex;
use std::time::Instant;

/// Processing mode for the audio processor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProcessingMode {
    /// No processing — STFT passthrough for testing.
    Bypass,
    /// STFT only — analysis → synthesis with no filtering.
    /// Useful for verifying transparent STFT round-trip.
    StftOnly,
    /// Full DeepFilterNet3 processing.
    DeepFilter,
}

/// Top-level audio processor.
pub struct AudioProcessor {
    analysis: StftAnalysis,
    synthesis: StftSynthesis,
    inference: Option<DeepFilterInference>,
    mode: ProcessingMode,

    /// Filter strength: 0.0 = bypass, 1.0 = full filtering.
    strength: f32,

    // Pre-allocated buffers
    spectrum: Vec<Complex<f32>>,
    filtered_spectrum: Vec<Complex<f32>>,

    /// Last processing time in microseconds (for latency monitoring).
    last_process_us: u64,
}

impl AudioProcessor {
    /// Create a new processor without ML models (STFT-only or bypass mode).
    pub fn new_passthrough() -> Self {
        Self {
            analysis: StftAnalysis::new(),
            synthesis: StftSynthesis::new(),
            inference: None,
            mode: ProcessingMode::Bypass,
            strength: 1.0,
            spectrum: vec![Complex::new(0.0, 0.0); N_FREQS],
            filtered_spectrum: vec![Complex::new(0.0, 0.0); N_FREQS],
            last_process_us: 0,
        }
    }

    /// Create a new processor with DeepFilterNet3 inference.
    pub fn new_with_inference(inference: DeepFilterInference) -> Self {
        Self {
            analysis: StftAnalysis::new(),
            synthesis: StftSynthesis::new(),
            inference: Some(inference),
            mode: ProcessingMode::DeepFilter,
            strength: 1.0,
            spectrum: vec![Complex::new(0.0, 0.0); N_FREQS],
            filtered_spectrum: vec![Complex::new(0.0, 0.0); N_FREQS],
            last_process_us: 0,
        }
    }

    /// Process one hop of audio samples.
    ///
    /// `input`: exactly `HOP_SIZE` (480) samples of input audio.
    /// `output`: exactly `HOP_SIZE` samples of processed audio.
    ///
    /// NOT real-time safe: may allocate during ML inference.
    /// Must be called from the processing thread, never from audio callbacks.
    pub fn process_hop(&mut self, input: &[f32], output: &mut [f32]) -> Result<()> {
        assert_eq!(input.len(), HOP_SIZE);
        assert_eq!(output.len(), HOP_SIZE);

        let start = Instant::now();

        match self.mode {
            ProcessingMode::Bypass => {
                // Direct copy, no STFT
                output.copy_from_slice(input);
            }
            ProcessingMode::StftOnly => {
                // STFT analysis → synthesis (no filtering)
                self.analysis.process(input, &mut self.spectrum);
                self.synthesis.process(&self.spectrum, output);
            }
            ProcessingMode::DeepFilter => {
                // Full pipeline: STFT → inference → ISTFT
                self.analysis.process(input, &mut self.spectrum);

                if let Some(ref mut inference) = self.inference {
                    // Save unfiltered spectrum for strength blending
                    self.filtered_spectrum.copy_from_slice(&self.spectrum);

                    // Run inference
                    inference.process_frame(&mut self.filtered_spectrum)?;

                    // Blend between original and filtered based on strength
                    if self.strength < 1.0 {
                        let s = self.strength;
                        let inv_s = 1.0 - s;
                        for i in 0..N_FREQS {
                            self.filtered_spectrum[i] =
                                self.spectrum[i] * inv_s + self.filtered_spectrum[i] * s;
                        }
                    }

                    self.synthesis.process(&self.filtered_spectrum, output);
                } else {
                    // No inference engine — fall back to STFT passthrough
                    self.synthesis.process(&self.spectrum, output);
                }
            }
        }

        self.last_process_us = start.elapsed().as_micros() as u64;

        Ok(())
    }

    /// Set the processing mode.
    pub fn set_mode(&mut self, mode: ProcessingMode) {
        self.mode = mode;
    }

    /// Get the current processing mode.
    pub fn mode(&self) -> ProcessingMode {
        self.mode
    }

    /// Set the filter strength (0.0 = bypass, 1.0 = full).
    pub fn set_strength(&mut self, strength: f32) {
        self.strength = strength.clamp(0.0, 1.0);
    }

    /// Get the filter strength.
    pub fn strength(&self) -> f32 {
        self.strength
    }

    /// Get the last frame's processing time in microseconds.
    pub fn last_process_time_us(&self) -> u64 {
        self.last_process_us
    }

    /// Reset all internal state.
    pub fn reset(&mut self) {
        self.analysis.reset();
        self.synthesis.reset();
        if let Some(ref mut inference) = self.inference {
            inference.reset();
        }
        self.spectrum.fill(Complex::new(0.0, 0.0));
        self.filtered_spectrum.fill(Complex::new(0.0, 0.0));
    }

    /// Whether the processor has ML inference capability.
    pub fn has_inference(&self) -> bool {
        self.inference.is_some()
    }
}
