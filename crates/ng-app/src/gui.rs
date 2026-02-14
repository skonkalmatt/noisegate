//! Main GUI window using egui/eframe.
//!
//! Provides:
//! - Input/output device selection dropdowns
//! - Filter enable/disable toggle
//! - Filter strength slider
//! - Processing mode selector
//! - Real-time latency and stats display
//! - VB-Cable detection status

use crate::settings::Settings;
use eframe::egui;
use ng_audio::device::{self, DeviceInfo};
use ng_pipeline::PipelineControl;
use std::time::{Duration, Instant};
use tracing::{error, info};

/// The main application GUI.
pub struct NoiseGateApp {
    /// Shared pipeline control.
    control: PipelineControl,

    /// Application settings.
    settings: Settings,

    /// Available input devices.
    input_devices: Vec<DeviceInfo>,
    /// Available output devices.
    output_devices: Vec<DeviceInfo>,

    /// Currently selected input device index.
    selected_input: usize,
    /// Currently selected output device index.
    selected_output: usize,

    /// Filter enabled state (mirrors control).
    filter_enabled: bool,
    /// Filter strength (mirrors control).
    filter_strength: f32,
    /// Processing mode index.
    mode_index: usize,

    /// VB-Cable detected?
    vb_cable_detected: bool,

    /// Whether pipeline needs restart (device changed).
    pub needs_restart: bool,

    /// Smoothed latency for display.
    display_latency_us: f64,

    /// Last device refresh time.
    last_device_refresh: Instant,
}

impl NoiseGateApp {
    pub fn new(control: PipelineControl, settings: Settings) -> Self {
        let input_devices = device::list_input_devices().unwrap_or_default();
        let output_devices = device::list_output_devices().unwrap_or_default();

        let vb_cable_detected = input_devices.iter().any(|d| d.is_vb_cable);

        // Find selected device indices
        let selected_input = settings
            .input_device
            .as_ref()
            .and_then(|name| input_devices.iter().position(|d| &d.name == name))
            .or_else(|| input_devices.iter().position(|d| d.is_vb_cable))
            .unwrap_or(0);

        let selected_output = settings
            .output_device
            .as_ref()
            .and_then(|name| output_devices.iter().position(|d| &d.name == name))
            .or_else(|| {
                output_devices
                    .iter()
                    .position(|d| d.is_default && !d.is_vb_cable)
            })
            .unwrap_or(0);

        let mode_index = settings.mode_as_u32() as usize;
        let filter_enabled = settings.filter_enabled;
        let filter_strength = settings.filter_strength;

        Self {
            control,
            settings,
            input_devices,
            output_devices,
            selected_input,
            selected_output,
            filter_enabled,
            filter_strength,
            mode_index,
            vb_cable_detected,
            needs_restart: false,
            display_latency_us: 0.0,
            last_device_refresh: Instant::now(),
        }
    }

    /// Get the currently selected input device name.
    pub fn selected_input_name(&self) -> Option<&str> {
        self.input_devices
            .get(self.selected_input)
            .map(|d| d.name.as_str())
    }

    /// Get the currently selected output device name.
    pub fn selected_output_name(&self) -> Option<&str> {
        self.output_devices
            .get(self.selected_output)
            .map(|d| d.name.as_str())
    }

    /// Save current state to settings and persist.
    pub fn save_settings(&mut self) {
        self.settings.input_device = self.selected_input_name().map(String::from);
        self.settings.output_device = self.selected_output_name().map(String::from);
        self.settings.filter_strength = self.filter_strength;
        self.settings.filter_enabled = self.filter_enabled;
        self.settings.processing_mode = match self.mode_index {
            0 => "bypass".to_string(),
            1 => "stft_only".to_string(),
            _ => "deepfilter".to_string(),
        };

        if let Err(e) = self.settings.save() {
            error!("Failed to save settings: {e}");
        }
    }
}

impl eframe::App for NoiseGateApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Request repaint for live stats updates
        ctx.request_repaint_after(Duration::from_millis(100));

        // Smooth latency display
        let raw_latency = self.control.latency_us() as f64;
        self.display_latency_us = self.display_latency_us * 0.9 + raw_latency * 0.1;

        // Refresh device list periodically
        if self.last_device_refresh.elapsed() > Duration::from_secs(5) {
            self.last_device_refresh = Instant::now();
            if let Ok(devs) = device::list_input_devices() {
                self.vb_cable_detected = devs.iter().any(|d| d.is_vb_cable);
                self.input_devices = devs;
            }
            if let Ok(devs) = device::list_output_devices() {
                self.output_devices = devs;
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("NoiseGate");
            ui.label("Real-time audio output noise filter");
            ui.separator();

            // VB-Cable status
            if !self.vb_cable_detected {
                ui.horizontal(|ui| {
                    ui.colored_label(egui::Color32::YELLOW, "VB-Cable not detected.");
                    ui.label("Install VB-Cable and set Discord output to 'CABLE Input'.");
                });
                ui.separator();
            }

            // Device selection
            ui.heading("Audio Devices");
            ui.horizontal(|ui| {
                ui.label("Input (capture):");
                let prev = self.selected_input;
                egui::ComboBox::from_id_salt("input_device")
                    .selected_text(
                        self.input_devices
                            .get(self.selected_input)
                            .map(|d| d.name.as_str())
                            .unwrap_or("None"),
                    )
                    .show_ui(ui, |ui| {
                        for (i, dev) in self.input_devices.iter().enumerate() {
                            let label = if dev.is_vb_cable {
                                format!("{} [VB-Cable]", dev.name)
                            } else if dev.is_default {
                                format!("{} [Default]", dev.name)
                            } else {
                                dev.name.clone()
                            };
                            ui.selectable_value(&mut self.selected_input, i, label);
                        }
                    });
                if self.selected_input != prev {
                    self.needs_restart = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label("Output (playback):");
                let prev = self.selected_output;
                egui::ComboBox::from_id_salt("output_device")
                    .selected_text(
                        self.output_devices
                            .get(self.selected_output)
                            .map(|d| d.name.as_str())
                            .unwrap_or("None"),
                    )
                    .show_ui(ui, |ui| {
                        for (i, dev) in self.output_devices.iter().enumerate() {
                            let label = if dev.is_vb_cable {
                                format!("{} [VB-Cable]", dev.name)
                            } else if dev.is_default {
                                format!("{} [Default]", dev.name)
                            } else {
                                dev.name.clone()
                            };
                            ui.selectable_value(&mut self.selected_output, i, label);
                        }
                    });
                if self.selected_output != prev {
                    self.needs_restart = true;
                }
            });

            ui.separator();

            // Filter controls
            ui.heading("Filter Controls");

            ui.horizontal(|ui| {
                let label = if self.filter_enabled {
                    "Filter: ON"
                } else {
                    "Filter: OFF"
                };
                if ui.toggle_value(&mut self.filter_enabled, label).changed() {
                    self.control.set_enabled(self.filter_enabled);
                }
            });

            ui.horizontal(|ui| {
                ui.label("Strength:");
                if ui
                    .add(egui::Slider::new(&mut self.filter_strength, 0.0..=1.0).step_by(0.01))
                    .changed()
                {
                    self.control.set_strength(self.filter_strength);
                }
            });

            ui.horizontal(|ui| {
                ui.label("Mode:");
                let modes = ["Bypass", "STFT Only", "DeepFilter"];
                for (i, &mode) in modes.iter().enumerate() {
                    if ui
                        .selectable_label(self.mode_index == i, mode)
                        .clicked()
                    {
                        self.mode_index = i;
                        self.control.set_mode(i as u32);
                    }
                }
            });

            ui.separator();

            // Stats
            ui.heading("Stats");
            let running = self.control.is_running();
            ui.horizontal(|ui| {
                ui.label("Pipeline:");
                if running {
                    ui.colored_label(egui::Color32::GREEN, "Running");
                } else {
                    ui.colored_label(egui::Color32::RED, "Stopped");
                }
            });

            ui.label(format!(
                "Processing latency: {:.1} µs ({:.2} ms)",
                self.display_latency_us,
                self.display_latency_us / 1000.0,
            ));
            ui.label(format!(
                "Frames processed: {}",
                self.control.frames_processed()
            ));
            ui.label(format!("Buffer underruns: {}", self.control.underruns()));
            ui.label(format!("Buffer overruns: {}", self.control.overruns()));

            ui.separator();

            // Save button
            if ui.button("Save Settings").clicked() {
                self.save_settings();
                info!("Settings saved");
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_settings();
        self.control.request_shutdown();
    }
}
