pub mod capture;
pub mod device;
pub mod playback;
pub mod ringbuffer;

/// Default sample rate for the entire pipeline.
pub const SAMPLE_RATE: u32 = 48000;

/// Ring buffer capacity in samples. Sized for ~80ms at 48kHz to absorb
/// timing jitter between capture and playback callbacks.
pub const RING_BUFFER_CAPACITY: usize = 48000 / 10 * 8; // ~3840 samples ≈ 80ms
