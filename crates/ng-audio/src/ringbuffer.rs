//! Lock-free SPSC ring buffer wrapper for real-time audio.
//!
//! Wraps `ringbuf` to provide a typed audio ring buffer that is safe to use
//! from cpal audio callbacks (no allocation, no locks).

use ringbuf::{
    traits::{Consumer, Observer, Producer, Split},
    HeapRb,
};

/// Producer half of the audio ring buffer. Send audio into the buffer.
/// Safe to use from real-time audio callbacks.
pub struct RingProducer {
    inner: ringbuf::HeapProd<f32>,
}

/// Consumer half of the audio ring buffer. Read audio from the buffer.
/// Safe to use from real-time audio callbacks.
pub struct RingConsumer {
    inner: ringbuf::HeapCons<f32>,
}

// SAFETY: The ring buffer halves are designed for single-producer single-consumer
// across threads. ringbuf guarantees this is safe.
unsafe impl Send for RingProducer {}
unsafe impl Send for RingConsumer {}

/// Create a new SPSC ring buffer pair with the given capacity in samples.
///
/// A good default is `4 * max_expected_callback_size` to absorb timing jitter.
/// For 48kHz with 10ms callbacks (480 samples), use at least 1920.
pub fn create_ring_buffer(capacity: usize) -> (RingProducer, RingConsumer) {
    let rb = HeapRb::<f32>::new(capacity);
    let (prod, cons) = rb.split();
    (RingProducer { inner: prod }, RingConsumer { inner: cons })
}

impl RingProducer {
    /// Push samples into the ring buffer. Returns the number of samples actually written.
    /// Never blocks. If the buffer is full, excess samples are dropped.
    #[inline]
    pub fn push_slice(&mut self, data: &[f32]) -> usize {
        self.inner.push_slice(data)
    }

    /// Number of samples that can be written without dropping.
    #[inline]
    pub fn available(&self) -> usize {
        self.inner.vacant_len()
    }
}

impl RingConsumer {
    /// Pop samples from the ring buffer into `data`. Returns the number of samples read.
    /// Never blocks. If the buffer has fewer samples than requested, only available
    /// samples are read (remaining slots in `data` are untouched).
    #[inline]
    pub fn pop_slice(&mut self, data: &mut [f32]) -> usize {
        self.inner.pop_slice(data)
    }

    /// Number of samples available to read.
    #[inline]
    pub fn available(&self) -> usize {
        self.inner.occupied_len()
    }
}
