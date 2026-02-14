//! GRU hidden state persistence for DeepFilterNet3.
//!
//! DeepFilterNet3 uses GRU (Gated Recurrent Unit) layers that maintain hidden
//! state across frames. The ONNX models expose these as explicit input/output
//! tensors that we must persist between inference calls.

use ndarray::Array3;

/// Holds all GRU hidden states for the DeepFilterNet3 model.
///
/// These states are initialized to zeros and updated after each inference frame.
/// They must persist between frames for the model to produce coherent output.
pub struct DeepFilterState {
    /// Encoder GRU hidden state.
    /// Shape depends on model architecture, typically [1, hidden_size].
    pub enc_hidden: Vec<Array3<f32>>,

    /// ERB decoder GRU hidden state.
    pub erb_dec_hidden: Vec<Array3<f32>>,

    /// DF decoder GRU hidden state.
    pub df_dec_hidden: Vec<Array3<f32>>,

    /// Rolling buffer of previous DF coefficients for the DF decoder.
    /// Shape: [1, df_order, nb_df * 2] (real + imag interleaved).
    pub df_coefs_buf: Option<Array3<f32>>,

    /// Frame counter for tracking state lifecycle.
    pub frame_count: u64,
}

impl DeepFilterState {
    /// Create a new state with all zeros.
    ///
    /// The actual dimensions will be set on first inference when we inspect
    /// the model's expected input shapes, or can be pre-configured.
    pub fn new() -> Self {
        Self {
            enc_hidden: Vec::new(),
            erb_dec_hidden: Vec::new(),
            df_dec_hidden: Vec::new(),
            df_coefs_buf: None,
            frame_count: 0,
        }
    }

    /// Initialize encoder hidden states.
    pub fn init_enc_hidden(&mut self, shapes: &[(usize, usize, usize)]) {
        self.enc_hidden = shapes
            .iter()
            .map(|&(d0, d1, d2)| Array3::zeros((d0, d1, d2)))
            .collect();
    }

    /// Initialize ERB decoder hidden states.
    pub fn init_erb_dec_hidden(&mut self, shapes: &[(usize, usize, usize)]) {
        self.erb_dec_hidden = shapes
            .iter()
            .map(|&(d0, d1, d2)| Array3::zeros((d0, d1, d2)))
            .collect();
    }

    /// Initialize DF decoder hidden states.
    pub fn init_df_dec_hidden(&mut self, shapes: &[(usize, usize, usize)]) {
        self.df_dec_hidden = shapes
            .iter()
            .map(|&(d0, d1, d2)| Array3::zeros((d0, d1, d2)))
            .collect();
    }

    /// Initialize the DF coefficients buffer.
    pub fn init_df_coefs(&mut self, df_order: usize, nb_df: usize) {
        // Shape: [1, df_order, nb_df * 2]
        self.df_coefs_buf = Some(Array3::zeros((1, df_order, nb_df * 2)));
    }

    /// Reset all states to zeros (e.g., on audio stream restart).
    pub fn reset(&mut self) {
        for h in &mut self.enc_hidden {
            h.fill(0.0);
        }
        for h in &mut self.erb_dec_hidden {
            h.fill(0.0);
        }
        for h in &mut self.df_dec_hidden {
            h.fill(0.0);
        }
        if let Some(ref mut buf) = self.df_coefs_buf {
            buf.fill(0.0);
        }
        self.frame_count = 0;
    }

    /// Increment the frame counter and return the new count.
    pub fn advance_frame(&mut self) -> u64 {
        self.frame_count += 1;
        self.frame_count
    }
}

impl Default for DeepFilterState {
    fn default() -> Self {
        Self::new()
    }
}
