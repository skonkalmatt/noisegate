//! TOML configuration persistence.
//!
//! Settings are stored in the user's app data directory:
//! `%APPDATA%/NoiseGate/settings.toml` (Windows)

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Application settings persisted to disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Input device name (typically VB-Cable Output).
    #[serde(default)]
    pub input_device: Option<String>,

    /// Output device name (real speakers/headphones).
    #[serde(default)]
    pub output_device: Option<String>,

    /// Filter strength (0.0 - 1.0).
    #[serde(default = "default_strength")]
    pub filter_strength: f32,

    /// Whether filtering is enabled on startup.
    #[serde(default = "default_true")]
    pub filter_enabled: bool,

    /// Processing mode: "bypass", "stft_only", or "deepfilter".
    #[serde(default = "default_mode")]
    pub processing_mode: String,

    /// Whether to start minimized to system tray.
    #[serde(default)]
    pub start_minimized: bool,

    /// Whether to use CUDA acceleration.
    #[serde(default = "default_true")]
    pub use_cuda: bool,

    /// Path to ONNX model directory.
    #[serde(default = "default_model_dir")]
    pub model_dir: String,

    /// Window position and size.
    #[serde(default)]
    pub window: WindowSettings,
}

/// Persisted window state.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WindowSettings {
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

fn default_strength() -> f32 {
    1.0
}
fn default_true() -> bool {
    true
}
fn default_mode() -> String {
    "deepfilter".to_string()
}
fn default_model_dir() -> String {
    "models/DeepFilterNet3".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            filter_strength: default_strength(),
            filter_enabled: true,
            processing_mode: default_mode(),
            start_minimized: false,
            use_cuda: true,
            model_dir: default_model_dir(),
            window: WindowSettings::default(),
        }
    }
}

impl Settings {
    /// Load settings from disk, or return defaults if file doesn't exist.
    pub fn load() -> Result<Self> {
        let path = settings_path()?;
        if !path.exists() {
            tracing::info!("No settings file found, using defaults");
            return Ok(Self::default());
        }

        let contents = std::fs::read_to_string(&path)
            .with_context(|| format!("Failed to read settings from {}", path.display()))?;

        let settings: Settings = toml::from_str(&contents)
            .with_context(|| format!("Failed to parse settings from {}", path.display()))?;

        tracing::info!("Loaded settings from {}", path.display());
        Ok(settings)
    }

    /// Save settings to disk.
    pub fn save(&self) -> Result<()> {
        let path = settings_path()?;

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create settings dir: {}", parent.display()))?;
        }

        let contents = toml::to_string_pretty(self)
            .context("Failed to serialize settings")?;

        std::fs::write(&path, contents)
            .with_context(|| format!("Failed to write settings to {}", path.display()))?;

        tracing::debug!("Settings saved to {}", path.display());
        Ok(())
    }

    /// Convert processing mode string to numeric mode for PipelineControl.
    pub fn mode_as_u32(&self) -> u32 {
        match self.processing_mode.as_str() {
            "bypass" => 0,
            "stft_only" => 1,
            "deepfilter" => 2,
            _ => 2,
        }
    }
}

/// Get the path to the settings file.
fn settings_path() -> Result<PathBuf> {
    let config_dir = dirs::config_dir()
        .context("Could not determine config directory")?;
    Ok(config_dir.join("NoiseGate").join("settings.toml"))
}
