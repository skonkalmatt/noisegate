//! Atomic shared state for pipeline control.
//!
//! These atomics allow the GUI thread to communicate with the processing
//! thread without locks or blocking. All values are updated atomically.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

/// Shared control state between the GUI and the processing pipeline.
///
/// Clone this to share between threads — it's backed by Arc'd atomics.
#[derive(Clone)]
pub struct PipelineControl {
    inner: Arc<PipelineControlInner>,
}

struct PipelineControlInner {
    /// Whether filtering is enabled (false = bypass/passthrough).
    enabled: AtomicBool,

    /// Filter strength as fixed-point: 0-1000 maps to 0.0-1.0.
    /// Using integer atomics avoids f32 atomic issues.
    strength: AtomicU32,

    /// Whether the pipeline should shut down.
    shutdown: AtomicBool,

    /// Last measured processing latency in microseconds.
    latency_us: AtomicU64,

    /// Total frames processed.
    frames_processed: AtomicU64,

    /// Number of buffer underruns detected.
    underruns: AtomicU64,

    /// Number of buffer overruns (dropped samples).
    overruns: AtomicU64,

    /// Whether the pipeline is currently running.
    running: AtomicBool,

    /// Processing mode: 0=Bypass, 1=StftOnly, 2=DeepFilter.
    mode: AtomicU32,
}

impl PipelineControl {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(PipelineControlInner {
                enabled: AtomicBool::new(true),
                strength: AtomicU32::new(1000), // 1.0
                shutdown: AtomicBool::new(false),
                latency_us: AtomicU64::new(0),
                frames_processed: AtomicU64::new(0),
                underruns: AtomicU64::new(0),
                overruns: AtomicU64::new(0),
                running: AtomicBool::new(false),
                mode: AtomicU32::new(2), // DeepFilter by default
            }),
        }
    }

    // --- Setters (called from GUI thread) ---

    pub fn set_enabled(&self, enabled: bool) {
        self.inner.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn set_strength(&self, strength: f32) {
        let val = (strength.clamp(0.0, 1.0) * 1000.0) as u32;
        self.inner.strength.store(val, Ordering::Relaxed);
    }

    pub fn request_shutdown(&self) {
        self.inner.shutdown.store(true, Ordering::Relaxed);
    }

    pub fn set_mode(&self, mode: u32) {
        self.inner.mode.store(mode, Ordering::Relaxed);
    }

    // --- Getters (called from any thread) ---

    pub fn is_enabled(&self) -> bool {
        self.inner.enabled.load(Ordering::Relaxed)
    }

    pub fn strength(&self) -> f32 {
        self.inner.strength.load(Ordering::Relaxed) as f32 / 1000.0
    }

    pub fn should_shutdown(&self) -> bool {
        self.inner.shutdown.load(Ordering::Relaxed)
    }

    pub fn latency_us(&self) -> u64 {
        self.inner.latency_us.load(Ordering::Relaxed)
    }

    pub fn frames_processed(&self) -> u64 {
        self.inner.frames_processed.load(Ordering::Relaxed)
    }

    pub fn underruns(&self) -> u64 {
        self.inner.underruns.load(Ordering::Relaxed)
    }

    pub fn overruns(&self) -> u64 {
        self.inner.overruns.load(Ordering::Relaxed)
    }

    pub fn is_running(&self) -> bool {
        self.inner.running.load(Ordering::Relaxed)
    }

    pub fn mode(&self) -> u32 {
        self.inner.mode.load(Ordering::Relaxed)
    }

    // --- Stats updates (called from processing thread) ---

    pub fn report_latency(&self, us: u64) {
        self.inner.latency_us.store(us, Ordering::Relaxed);
    }

    pub fn increment_frames(&self) {
        self.inner.frames_processed.fetch_add(1, Ordering::Relaxed);
    }

    pub fn increment_underruns(&self) {
        self.inner.underruns.fetch_add(1, Ordering::Relaxed);
    }

    pub fn increment_overruns(&self) {
        self.inner.overruns.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_running(&self, running: bool) {
        self.inner.running.store(running, Ordering::Relaxed);
    }
}

impl Default for PipelineControl {
    fn default() -> Self {
        Self::new()
    }
}
