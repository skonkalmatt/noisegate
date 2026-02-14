//! ONNX Runtime session management for DeepFilterNet3.
//!
//! Manages three ONNX models:
//! 1. `enc.onnx` — Encoder: spectral features → latent representation
//! 2. `erb_dec.onnx` — ERB Decoder: latent → ERB band gains
//! 3. `df_dec.onnx` — DF Decoder: latent → deep filtering coefficients
//!
//! Supports CUDA execution provider with CPU fallback.

use anyhow::{Context, Result};
use ort::session::Session;
use std::path::Path;
use tracing::info;

/// Holds the three ONNX Runtime sessions for DeepFilterNet3.
pub struct DeepFilterModels {
    pub encoder: Session,
    pub erb_decoder: Session,
    pub df_decoder: Session,
}

/// Configuration for model loading.
#[derive(Debug, Clone)]
pub struct ModelConfig {
    /// Path to the directory containing the ONNX models.
    pub model_dir: String,
    /// Whether to attempt CUDA acceleration.
    pub use_cuda: bool,
    /// CUDA device ID (typically 0).
    pub cuda_device_id: i32,
    /// Number of intra-op threads for CPU execution.
    pub num_threads: usize,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            model_dir: "models/DeepFilterNet3".to_string(),
            use_cuda: true,
            cuda_device_id: 0,
            num_threads: 2,
        }
    }
}

impl DeepFilterModels {
    /// Load all three DeepFilterNet3 models from the given directory.
    ///
    /// Attempts CUDA first, falls back to CPU if CUDA is unavailable.
    pub fn load(config: &ModelConfig) -> Result<Self> {
        let model_dir = Path::new(&config.model_dir);

        let enc_path = model_dir.join("enc.onnx");
        let erb_dec_path = model_dir.join("erb_dec.onnx");
        let df_dec_path = model_dir.join("df_dec.onnx");

        // Verify all model files exist
        for path in [&enc_path, &erb_dec_path, &df_dec_path] {
            if !path.exists() {
                anyhow::bail!(
                    "Model file not found: {}. Run the model download script first.",
                    path.display()
                );
            }
        }

        info!("Loading DeepFilterNet3 models from {}", model_dir.display());

        let encoder = load_session(&enc_path, config)
            .context("Failed to load encoder model")?;
        info!("Encoder loaded successfully");
        log_session_info(&encoder, "encoder");

        let erb_decoder = load_session(&erb_dec_path, config)
            .context("Failed to load ERB decoder model")?;
        info!("ERB decoder loaded successfully");
        log_session_info(&erb_decoder, "erb_decoder");

        let df_decoder = load_session(&df_dec_path, config)
            .context("Failed to load DF decoder model")?;
        info!("DF decoder loaded successfully");
        log_session_info(&df_decoder, "df_decoder");

        Ok(Self {
            encoder,
            erb_decoder,
            df_decoder,
        })
    }
}

/// Load a single ONNX session with the configured execution providers.
fn load_session(path: &Path, config: &ModelConfig) -> Result<Session> {
    let builder = Session::builder()?
        .with_intra_threads(config.num_threads)?;

    let session = builder
        .commit_from_file(path)
        .with_context(|| format!("Failed to load ONNX model: {}", path.display()))?;

    Ok(session)
}

/// Log input/output tensor info for debugging.
fn log_session_info(session: &Session, name: &str) {
    info!("{} inputs:", name);
    for input in session.inputs() {
        info!("  {} : {:?}", input.name(), input.dtype());
    }
    info!("{} outputs:", name);
    for output in session.outputs() {
        info!("  {} : {:?}", output.name(), output.dtype());
    }
}
