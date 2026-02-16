# NoiseGate Architecture (Cross-platform Pivot)

## Key Decision (2026-02-15)
We are pivoting from a Windows/WASAPI-first assumption to **cross-platform**.

### Audio I/O
- Use **`cpal`** as the only audio I/O abstraction.
- No direct WASAPI bindings in core code.
- This enables:
  - Windows (WASAPI via cpal)
  - Linux (ALSA/PulseAudio via cpal)
  - macOS (CoreAudio via cpal)

### Separation of Concerns
We want a clean split:

1. **Audio backend (platform-specific only through cpal)**
   - Device enumeration
   - Capture stream
   - Playback stream
   - Buffering / ring buffers

2. **DSP / filtering (platform-independent)**
   - Noise gating / thresholds
   - STFT / iSTFT
   - DeepFilterNet inference (optional module)
   - Unit-testable offline (process WAV buffers)

3. **Pipeline glue**
   - Real-time thread orchestration
   - Backpressure / underrun handling
   - Metrics

4. **App UI**
   - Device selection
   - Mode selection (Bypass / Gate / DeepFilter)
   - Strength sliders

## Linux-first Dev Strategy
Because the agents run in a Linux container:
- Engineer builds and runs on Linux.
- We validate correctness and latency on Linux.
- Windows packaging and VB-Cable routing becomes a later validation step.

## Acceptance Criteria for the Pivot
- `cargo build --release` succeeds in container
- app launches and enumerates devices
- can select an input and output device and get audible passthrough
- DSP module compiles and can be tested independently
