//! STFT analysis/synthesis with overlap-add reconstruction.
//!
//! Uses DeepFilterNet3's exact parameters:
//! - FFT size: 960
//! - Hop size: 480 (50% overlap)
//! - Hann window
//! - Sample rate: 48000 Hz

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::f32::consts::PI;
use std::sync::Arc;

/// DeepFilterNet3 STFT parameters.
pub const FFT_SIZE: usize = 960;
pub const HOP_SIZE: usize = 480;
pub const N_FREQS: usize = FFT_SIZE / 2 + 1; // 481

/// STFT analyzer: converts time-domain audio frames to frequency-domain.
pub struct StftAnalysis {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    /// Internal buffer holding the last FFT_SIZE samples for windowing.
    input_buf: Vec<f32>,
    /// Scratch buffer for FFT computation.
    fft_scratch: Vec<Complex<f32>>,
}

/// STFT synthesizer: converts frequency-domain back to time-domain with overlap-add.
pub struct StftSynthesis {
    ifft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    /// Overlap-add buffer. Accumulates overlapping reconstructed frames.
    overlap_buf: Vec<f32>,
    /// Scratch buffer for IFFT computation.
    ifft_scratch: Vec<Complex<f32>>,
}

impl StftAnalysis {
    pub fn new() -> Self {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let scratch_len = fft.get_inplace_scratch_len();
        let window = hann_window(FFT_SIZE);

        Self {
            fft,
            window,
            input_buf: vec![0.0; FFT_SIZE],
            fft_scratch: vec![Complex::new(0.0, 0.0); scratch_len],
        }
    }

    /// Process one hop of input samples and produce the frequency-domain representation.
    ///
    /// `hop` must be exactly `HOP_SIZE` samples.
    /// Returns `N_FREQS` complex frequency bins.
    pub fn process(&mut self, hop: &[f32], output: &mut [Complex<f32>]) {
        assert_eq!(hop.len(), HOP_SIZE);
        assert!(output.len() >= N_FREQS);

        // Shift input buffer left by HOP_SIZE and append new hop
        self.input_buf.copy_within(HOP_SIZE.., 0);
        self.input_buf[FFT_SIZE - HOP_SIZE..].copy_from_slice(hop);

        // Apply window and convert to complex
        let mut fft_buf: Vec<Complex<f32>> = self
            .input_buf
            .iter()
            .zip(&self.window)
            .map(|(&s, &w)| Complex::new(s * w, 0.0))
            .collect();

        // In-place FFT
        self.fft
            .process_with_scratch(&mut fft_buf, &mut self.fft_scratch);

        // Copy positive frequencies (including DC and Nyquist)
        output[..N_FREQS].copy_from_slice(&fft_buf[..N_FREQS]);
    }

    /// Reset internal state (e.g., on stream restart).
    pub fn reset(&mut self) {
        self.input_buf.fill(0.0);
    }
}

impl StftSynthesis {
    pub fn new() -> Self {
        let mut planner = FftPlanner::new();
        let ifft = planner.plan_fft_inverse(FFT_SIZE);
        let scratch_len = ifft.get_inplace_scratch_len();
        let window = hann_window(FFT_SIZE);

        Self {
            ifft,
            window,
            overlap_buf: vec![0.0; FFT_SIZE],
            ifft_scratch: vec![Complex::new(0.0, 0.0); scratch_len],
        }
    }

    /// Synthesize one hop of time-domain audio from frequency-domain bins.
    ///
    /// `input` must contain at least `N_FREQS` complex bins (positive frequencies).
    /// `output` receives exactly `HOP_SIZE` samples.
    pub fn process(&mut self, input: &[Complex<f32>], output: &mut [f32]) {
        assert!(input.len() >= N_FREQS);
        assert_eq!(output.len(), HOP_SIZE);

        // Reconstruct full spectrum (conjugate symmetry)
        let mut ifft_buf = vec![Complex::new(0.0, 0.0); FFT_SIZE];
        ifft_buf[..N_FREQS].copy_from_slice(&input[..N_FREQS]);
        for i in 1..N_FREQS - 1 {
            ifft_buf[FFT_SIZE - i] = input[i].conj();
        }

        // In-place IFFT
        self.ifft
            .process_with_scratch(&mut ifft_buf, &mut self.ifft_scratch);

        // Normalize IFFT output (rustfft doesn't normalize)
        let norm = 1.0 / FFT_SIZE as f32;

        // Apply synthesis window and accumulate into overlap buffer
        for i in 0..FFT_SIZE {
            self.overlap_buf[i] += ifft_buf[i].re * norm * self.window[i];
        }

        // Extract the first HOP_SIZE samples as output
        output.copy_from_slice(&self.overlap_buf[..HOP_SIZE]);

        // Shift overlap buffer left by HOP_SIZE
        self.overlap_buf.copy_within(HOP_SIZE.., 0);
        self.overlap_buf[FFT_SIZE - HOP_SIZE..].fill(0.0);
    }

    /// Reset internal state.
    pub fn reset(&mut self) {
        self.overlap_buf.fill(0.0);
    }
}

/// Generate a Hann window of the given length.
fn hann_window(len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let x = (PI * i as f32 / len as f32).sin();
            x * x
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hann_window_properties() {
        let w = hann_window(FFT_SIZE);
        assert_eq!(w.len(), FFT_SIZE);
        // Hann window starts and ends near zero
        assert!(w[0].abs() < 1e-6);
        assert!(w[FFT_SIZE - 1].abs() < 1e-6);
        // Peak at center
        assert!((w[FFT_SIZE / 2] - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_stft_roundtrip_energy_preservation() {
        // Generate a test signal
        let num_hops = 20;
        let total_samples = HOP_SIZE * num_hops;
        let signal: Vec<f32> = (0..total_samples)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / 48000.0).sin() * 0.5)
            .collect();

        let mut analysis = StftAnalysis::new();
        let mut synthesis = StftSynthesis::new();
        let mut spectrum = vec![Complex::new(0.0, 0.0); N_FREQS];
        let mut output = vec![0.0f32; total_samples];

        // Process through STFT analysis → synthesis
        for hop_idx in 0..num_hops {
            let hop_start = hop_idx * HOP_SIZE;
            let hop = &signal[hop_start..hop_start + HOP_SIZE];
            let out = &mut output[hop_start..hop_start + HOP_SIZE];

            analysis.process(hop, &mut spectrum);
            synthesis.process(&spectrum, out);
        }

        // Skip first frame (incomplete overlap-add window) and check energy preservation
        // With Hann window and 50% overlap, COLA property gives constant gain
        let skip = FFT_SIZE; // Skip initial transient
        if total_samples > skip + HOP_SIZE {
            let input_energy: f32 = signal[skip..total_samples - HOP_SIZE]
                .iter()
                .map(|&x| x * x)
                .sum();
            let output_energy: f32 = output[skip..total_samples - HOP_SIZE]
                .iter()
                .map(|&x| x * x)
                .sum();

            // Energy should be preserved within reasonable tolerance
            let ratio = output_energy / input_energy;
            assert!(
                (ratio - 1.0).abs() < 0.15,
                "Energy ratio {ratio} is too far from 1.0"
            );
        }
    }

    #[test]
    fn test_stft_dimensions() {
        let mut analysis = StftAnalysis::new();
        let hop = vec![0.0f32; HOP_SIZE];
        let mut spectrum = vec![Complex::new(0.0, 0.0); N_FREQS];
        analysis.process(&hop, &mut spectrum);
        assert_eq!(spectrum.len(), N_FREQS);
        assert_eq!(N_FREQS, 481);
    }
}
