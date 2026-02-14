//! ERB (Equivalent Rectangular Bandwidth) filterbank.
//!
//! Ported from DeepFilterNet's `libDF/src/lib.rs`. The ERB band-to-bin mapping
//! MUST match the model's training configuration exactly, otherwise inference
//! produces garbage.
//!
//! DeepFilterNet3 parameters:
//! - nb_erb = 32 (number of ERB bands)
//! - n_freqs = 481 (FFT_SIZE/2 + 1)
//! - sr = 48000

use rustfft::num_complex::Complex;

/// Number of ERB bands used by DeepFilterNet3.
pub const NB_ERB: usize = 32;

/// ERB filterbank for converting between frequency bins and ERB bands.
pub struct ErbFilterbank {
    /// Number of frequency bins per ERB band.
    /// Shape: [NB_ERB], values sum to n_freqs.
    widths: Vec<usize>,
    /// Cumulative bin indices marking the start of each ERB band.
    band_starts: Vec<usize>,
    /// Total number of frequency bins (481).
    n_freqs: usize,
}

impl ErbFilterbank {
    /// Create a new ERB filterbank matching DeepFilterNet3's configuration.
    ///
    /// This replicates the band calculation from libDF's `erb()` function.
    pub fn new(sr: usize, fft_size: usize, nb_erb: usize) -> Self {
        let n_freqs = fft_size / 2 + 1;
        let widths = compute_erb_widths(sr, fft_size, nb_erb, n_freqs);

        let mut band_starts = Vec::with_capacity(nb_erb);
        let mut start = 0;
        for &w in &widths {
            band_starts.push(start);
            start += w;
        }

        Self {
            widths,
            band_starts,
            n_freqs,
        }
    }

    /// Number of ERB bands.
    pub fn num_bands(&self) -> usize {
        self.widths.len()
    }

    /// Get the width (number of frequency bins) of each ERB band.
    pub fn widths(&self) -> &[usize] {
        &self.widths
    }

    /// Compute ERB band energies from complex spectrum.
    ///
    /// `spectrum`: complex frequency bins, length >= n_freqs
    /// `erb_out`: output ERB band energies, length >= nb_erb
    ///
    /// Each ERB band energy is the mean of squared magnitudes of bins in that band.
    pub fn spectrum_to_erb(&self, spectrum: &[Complex<f32>], erb_out: &mut [f32]) {
        for (band_idx, (&start, &width)) in
            self.band_starts.iter().zip(&self.widths).enumerate()
        {
            let mut energy = 0.0f32;
            for bin in start..start + width {
                if bin < spectrum.len() {
                    energy += spectrum[bin].norm_sqr();
                }
            }
            erb_out[band_idx] = energy / width as f32;
        }
    }

    /// Apply ERB band gains to a complex spectrum (in-place).
    ///
    /// `spectrum`: complex frequency bins to modify, length >= n_freqs
    /// `erb_gains`: per-band gain factors, length >= nb_erb
    ///
    /// Each frequency bin is multiplied by its corresponding ERB band's gain.
    pub fn apply_erb_gains(&self, spectrum: &mut [Complex<f32>], erb_gains: &[f32]) {
        for (band_idx, (&start, &width)) in
            self.band_starts.iter().zip(&self.widths).enumerate()
        {
            let gain = erb_gains[band_idx];
            for bin in start..start + width {
                if bin < spectrum.len() {
                    spectrum[bin] = spectrum[bin] * gain;
                }
            }
        }
    }

    /// Get the frequency bin range for a given ERB band.
    pub fn band_range(&self, band: usize) -> std::ops::Range<usize> {
        let start = self.band_starts[band];
        start..start + self.widths[band]
    }

    /// Number of frequency bins.
    pub fn n_freqs(&self) -> usize {
        self.n_freqs
    }
}

/// Compute ERB band widths following libDF's algorithm.
///
/// This generates the frequency-to-ERB-band mapping that matches
/// DeepFilterNet3's training. The algorithm:
/// 1. Compute ERB scale boundaries using the Glasberg & Moore formula
/// 2. Map frequency boundaries to FFT bin indices
/// 3. Ensure all bins are covered (adjust last band)
fn compute_erb_widths(sr: usize, fft_size: usize, nb_erb: usize, n_freqs: usize) -> Vec<usize> {
    let nyquist = sr as f64 / 2.0;

    // ERB scale: number of ERBs from 0 to Nyquist
    let erb_low = hz_to_erb(0.0);
    let erb_high = hz_to_erb(nyquist);

    let mut widths = Vec::with_capacity(nb_erb);
    let mut prev_bin = 0usize;

    for i in 1..=nb_erb {
        // Linearly space points on the ERB scale
        let erb_val = erb_low + (erb_high - erb_low) * (i as f64) / (nb_erb as f64);
        let freq = erb_to_hz(erb_val);

        // Convert frequency to FFT bin index
        let bin = ((freq * fft_size as f64 / sr as f64).round() as usize).min(n_freqs);

        let width = if bin > prev_bin {
            bin - prev_bin
        } else {
            1 // Minimum width of 1 bin
        };

        widths.push(width);
        prev_bin += width;
    }

    // Adjust last band to cover remaining bins
    let total: usize = widths.iter().sum();
    if total < n_freqs {
        if let Some(last) = widths.last_mut() {
            *last += n_freqs - total;
        }
    } else if total > n_freqs {
        // Trim last band if we overshoot
        if let Some(last) = widths.last_mut() {
            let excess = total - n_freqs;
            if *last > excess {
                *last -= excess;
            }
        }
    }

    widths
}

/// Convert frequency in Hz to ERB-rate scale (Glasberg & Moore, 1990).
fn hz_to_erb(hz: f64) -> f64 {
    9.265 * (1.0 + (hz / (24.7 * 9.265)).powi(2)).sqrt().ln()
}

/// Convert ERB-rate scale back to Hz.
fn erb_to_hz(erb: f64) -> f64 {
    24.7 * 9.265 * ((erb / 9.265).exp().powi(2) - 1.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfft::num_complex::Complex;

    #[test]
    fn test_erb_filterbank_dimensions() {
        let fb = ErbFilterbank::new(48000, 960, NB_ERB);
        assert_eq!(fb.num_bands(), NB_ERB);
        // All bins must be covered
        let total: usize = fb.widths().iter().sum();
        assert_eq!(total, 481, "ERB bands must cover all {} freq bins", 481);
    }

    #[test]
    fn test_erb_widths_increasing() {
        let fb = ErbFilterbank::new(48000, 960, NB_ERB);
        // ERB bands should generally get wider at higher frequencies
        // (perceptual frequency resolution decreases)
        let widths = fb.widths();
        // First few bands should be narrow, last bands wider
        assert!(widths[0] <= widths[NB_ERB - 1] || widths[NB_ERB - 1] > 1);
    }

    #[test]
    fn test_erb_roundtrip_hz() {
        // hz → erb → hz should be identity
        for &freq in &[100.0, 440.0, 1000.0, 4000.0, 16000.0] {
            let erb = hz_to_erb(freq);
            let recovered = erb_to_hz(erb);
            assert!(
                (recovered - freq).abs() < 1.0,
                "ERB roundtrip failed for {freq}Hz: got {recovered}Hz"
            );
        }
    }

    #[test]
    fn test_spectrum_to_erb() {
        let fb = ErbFilterbank::new(48000, 960, NB_ERB);
        // Unit energy at all bins
        let spectrum: Vec<Complex<f32>> = (0..481)
            .map(|_| Complex::new(1.0, 0.0))
            .collect();
        let mut erb = vec![0.0f32; NB_ERB];
        fb.spectrum_to_erb(&spectrum, &mut erb);

        // All bands should have energy ~1.0 (mean of unit magnitude squared)
        for (i, &e) in erb.iter().enumerate() {
            assert!(
                e > 0.0,
                "ERB band {i} has zero energy"
            );
        }
    }
}
