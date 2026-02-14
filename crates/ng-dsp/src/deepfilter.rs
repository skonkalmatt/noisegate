//! DeepFilterNet3 inference orchestrator.
//!
//! Coordinates the three-model inference pipeline:
//! 1. Prepare spectral features (ERB energies + DF complex coefficients)
//! 2. Run encoder
//! 3. Run ERB decoder → get ERB band gains
//! 4. Run DF decoder → get deep filtering coefficients
//! 5. Apply ERB gains and DF coefficients to the spectrum
//!
//! References:
//! - DeepFilterNet paper: https://arxiv.org/abs/2305.08227
//! - libDF source: https://github.com/Rikorose/DeepFilterNet

use crate::erb::{ErbFilterbank, NB_ERB};
use crate::model::DeepFilterModels;
use crate::state::DeepFilterState;
use crate::stft::N_FREQS;
use anyhow::Result;
use ort::value::Tensor;
use rustfft::num_complex::Complex;
use tracing::trace;

/// DeepFilterNet3 model hyperparameters.
pub const NB_DF: usize = 96;
pub const DF_ORDER: usize = 5;
pub const DF_LOOKAHEAD: usize = 2;

/// The DeepFilterNet3 inference engine.
///
/// This is NOT real-time safe. It allocates and runs ONNX inference.
/// Must be called from a dedicated processing thread, not from audio callbacks.
pub struct DeepFilterInference {
    models: DeepFilterModels,
    erb_fb: ErbFilterbank,
    state: DeepFilterState,

    // Pre-allocated buffers to minimize per-frame allocation
    erb_buf: Vec<f32>,
    /// Rolling buffer of recent spectra for DF processing
    spec_buf: Vec<Vec<Complex<f32>>>,
    spec_buf_idx: usize,
}

impl DeepFilterInference {
    /// Create a new inference engine with loaded models.
    pub fn new(models: DeepFilterModels) -> Self {
        let erb_fb = ErbFilterbank::new(48000, 960, NB_ERB);

        let mut state = DeepFilterState::new();
        state.init_enc_hidden(&[(1, 1, 256)]);
        state.init_erb_dec_hidden(&[(1, 1, 256)]);
        state.init_df_dec_hidden(&[(1, 1, 256)]);
        state.init_df_coefs(DF_ORDER, NB_DF);

        // Rolling buffer for DF_ORDER + DF_LOOKAHEAD frames
        let buf_size = DF_ORDER + DF_LOOKAHEAD;
        let spec_buf = (0..buf_size)
            .map(|_| vec![Complex::new(0.0, 0.0); N_FREQS])
            .collect();

        Self {
            models,
            erb_fb,
            state,
            erb_buf: vec![0.0; NB_ERB],
            spec_buf,
            spec_buf_idx: 0,
        }
    }

    /// Process one frame of spectral data through the DeepFilterNet3 pipeline.
    ///
    /// `spectrum` is modified in-place with the filtered result.
    /// This is the main entry point called once per STFT hop.
    pub fn process_frame(&mut self, spectrum: &mut [Complex<f32>]) -> Result<()> {
        assert!(spectrum.len() >= N_FREQS);

        // Store current spectrum in rolling buffer
        let buf_len = self.spec_buf.len();
        self.spec_buf[self.spec_buf_idx % buf_len][..N_FREQS]
            .copy_from_slice(&spectrum[..N_FREQS]);
        self.spec_buf_idx += 1;

        // Compute ERB features from spectrum
        self.erb_fb
            .spectrum_to_erb(&spectrum[..N_FREQS], &mut self.erb_buf);

        // Prepare encoder input tensors
        // ERB input shape: [1, 1, nb_erb]
        let erb_data: Vec<f32> = self.erb_buf.clone();
        let erb_input = Tensor::from_array(([1usize, 1, NB_ERB], erb_data))?;

        // DF spectral features: first NB_DF bins, real and imaginary interleaved
        // Shape: [1, 1, nb_df, 2]
        let mut df_data = vec![0.0f32; NB_DF * 2];
        for i in 0..NB_DF.min(N_FREQS) {
            df_data[i * 2] = spectrum[i].re;
            df_data[i * 2 + 1] = spectrum[i].im;
        }
        let df_input = Tensor::from_array(([1usize, 1, NB_DF, 2], df_data))?;

        // --- Run Encoder ---
        let enc_inputs = ort::inputs![
            "feat_erb" => erb_input,
            "feat_spec" => df_input,
        ];
        let enc_outputs = self.models.encoder.run(enc_inputs)?;

        // Extract encoder outputs and clone data for reuse across decoders
        // Shape derefs to &[i64], convert to Vec<i64> for passing to Tensor::from_array
        let (e0_shape, e0_slice) = enc_outputs[0].try_extract_tensor::<f32>()?;
        let e0_dims: Vec<i64> = e0_shape.iter().copied().collect();
        let e0_data: Vec<f32> = e0_slice.to_vec();

        let (e1_shape, e1_slice) = enc_outputs[1].try_extract_tensor::<f32>()?;
        let e1_dims: Vec<i64> = e1_shape.iter().copied().collect();
        let e1_data: Vec<f32> = e1_slice.to_vec();

        let (e2_shape, e2_slice) = enc_outputs[2].try_extract_tensor::<f32>()?;
        let e2_dims: Vec<i64> = e2_shape.iter().copied().collect();
        let e2_data: Vec<f32> = e2_slice.to_vec();

        // --- Run ERB Decoder ---
        let e0_for_erb = Tensor::from_array((e0_dims.as_slice(), e0_data.clone()))?;
        let e1_for_erb = Tensor::from_array((e1_dims.as_slice(), e1_data))?;

        let erb_dec_inputs = ort::inputs![
            "emb" => e0_for_erb,
            "e0" => e1_for_erb,
        ];
        let erb_dec_outputs = self.models.erb_decoder.run(erb_dec_inputs)?;

        let (_erb_shape, erb_gains_raw) = erb_dec_outputs[0].try_extract_tensor::<f32>()?;
        let erb_gains: Vec<f32> = erb_gains_raw.iter().map(|&g| sigmoid(g)).collect();

        // --- Run DF Decoder ---
        let e0_for_df = Tensor::from_array((e0_dims.as_slice(), e0_data))?;
        let e2_for_df = Tensor::from_array((e2_dims.as_slice(), e2_data))?;

        let df_dec_inputs = ort::inputs![
            "emb" => e0_for_df,
            "e0" => e2_for_df,
        ];
        let df_dec_outputs = self.models.df_decoder.run(df_dec_inputs)?;

        let (df_shape, df_coefs_data) = df_dec_outputs[0].try_extract_tensor::<f32>()?;
        let df_dims: Vec<usize> = df_shape.iter().map(|&d| d as usize).collect();
        let df_coefs: Vec<f32> = df_coefs_data.to_vec();

        // Drop all session outputs to release mutable borrows on self.models
        drop(df_dec_outputs);
        drop(erb_dec_outputs);
        drop(enc_outputs);

        // --- Apply ERB gains ---
        self.erb_fb.apply_erb_gains(
            &mut spectrum[..N_FREQS],
            &erb_gains[..NB_ERB.min(erb_gains.len())],
        );

        // --- Apply Deep Filtering ---
        self.apply_deep_filter_from_flat(spectrum, &df_coefs, &df_dims);

        self.state.advance_frame();
        trace!(frame = self.state.frame_count, "Processed frame");

        Ok(())
    }

    /// Apply deep filtering coefficients to the low-frequency bins.
    fn apply_deep_filter_from_flat(
        &self,
        spectrum: &mut [Complex<f32>],
        coefs: &[f32],
        shape: &[usize],
    ) {
        let buf_len = self.spec_buf.len();
        let df_order = if shape.len() >= 2 { shape[1] } else { DF_ORDER };
        let nb_df = if shape.len() >= 3 { shape[2] } else { NB_DF };

        for freq_bin in 0..nb_df.min(N_FREQS) {
            let mut filtered = Complex::new(0.0f32, 0.0);

            for tap in 0..df_order {
                // Flat index into [1, df_order, nb_df, 2]
                let base_idx = tap * nb_df * 2 + freq_bin * 2;
                let coef_re = if base_idx < coefs.len() { coefs[base_idx] } else { 0.0 };
                let coef_im = if base_idx + 1 < coefs.len() { coefs[base_idx + 1] } else { 0.0 };
                let coef = Complex::new(coef_re, coef_im);

                let hist_idx = if self.spec_buf_idx >= tap + 1 {
                    (self.spec_buf_idx - tap - 1) % buf_len
                } else {
                    0
                };
                let hist_sample = self.spec_buf[hist_idx][freq_bin];

                filtered += coef * hist_sample;
            }

            spectrum[freq_bin] = filtered;
        }
    }

    /// Reset all internal state (on stream restart, etc.).
    pub fn reset(&mut self) {
        self.state.reset();
        for buf in &mut self.spec_buf {
            buf.fill(Complex::new(0.0, 0.0));
        }
        self.spec_buf_idx = 0;
        self.erb_buf.fill(0.0);
    }
}

/// Sigmoid activation function.
#[inline]
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}
