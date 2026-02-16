# NoiseGate

Real-time audio output filter that removes mouth noises, chewing sounds, and other distracting noises from what you *hear* — not what you say.

## The Problem

Discord, Zoom, Teams, and every other voice app filter **your microphone** (input). Nobody filters **what you hear** (output). So when the person you're talking to is eating chips, smacking their lips, or breathing heavily into their mic, you hear all of it. There is no mainstream product that solves this.

NoiseGate sits between any voice app's audio output and your speakers/headphones, cleaning the audio in real time using a neural network (DeepFilterNet3) before it reaches your ears.

## How It Works (The Short Version)

```
Discord/Zoom/etc.
    │
    │  sends audio to a virtual speaker (VB-Cable)
    ▼
┌──────────────────────────┐
│  VB-Cable (virtual wire) │
└──────────┬───────────────┘
           │
           │  NoiseGate captures from VB-Cable
           ▼
┌──────────────────────────┐
│       NoiseGate          │
│                          │
│  1. Capture raw audio    │
│  2. Analyze frequencies  │
│  3. Neural network       │
│     removes noise        │
│  4. Reconstruct audio    │
│  5. Play to speakers     │
└──────────┬───────────────┘
           │
           │  clean audio
           ▼
    Your speakers/headphones
```

Instead of hearing Discord's audio directly, you hear it *after* NoiseGate has scrubbed out the gross stuff.

---

## Setup Guide

### Prerequisites

1. **Linux / Windows / macOS** — NoiseGate uses the cross-platform `cpal` crate for audio I/O. (Windows uses WASAPI *through cpal*.)

> Note: The initial MVP flow described below is Windows + VB-Cable. We are pivoting to validate the core pipeline on Linux first, then re-validate the routing on Windows.
2. **VB-Cable** (free) — A virtual audio cable that creates a software loopback between apps and NoiseGate.
3. **A GPU with CUDA support** (recommended) — For fast neural network inference. NoiseGate works on CPU too, just with higher latency.

### Step 1: Install VB-Cable

1. Download VB-Cable from [vb-audio.com/Cable](https://vb-audio.com/Cable/).
2. Run the installer as Administrator.
3. Restart your computer.
4. After restart, you should see two new audio devices in Windows Sound Settings:
   - **CABLE Input** — a virtual speaker (apps send audio here)
   - **CABLE Output** — a virtual microphone (NoiseGate reads from here)

### Step 2: Configure Your Voice App

You need to tell Discord (or Zoom, Teams, etc.) to send its audio to VB-Cable instead of directly to your speakers.

**Discord:**
1. Open Discord → Settings (gear icon) → Voice & Video.
2. Under **Output Device**, change it from "Default" to **CABLE Input (VB-Audio Virtual Cable)**.
3. Leave Input Device alone — that's your real mic and is unrelated to NoiseGate.

**Zoom:**
1. Settings → Audio → Speaker → select **CABLE Input (VB-Audio Virtual Cable)**.

**Any other app:**
- Find the audio/sound output setting and change it to **CABLE Input**.

> **Important:** Only change the output device for the specific app you want to filter. Do NOT change your Windows default output device — that should stay as your real speakers/headphones.

### Step 3: Configure VB-Cable Sample Rate (Recommended)

For best quality, set VB-Cable to 48kHz (the sample rate DeepFilterNet3 was trained on):

1. Open Windows Sound Settings → right-click **CABLE Input** → Properties → Advanced.
2. Set the format to **48000 Hz** (any bit depth is fine).
3. Do the same for **CABLE Output**.

### Step 4: Launch NoiseGate

1. Run `noisegate.exe`.
2. The app auto-detects VB-Cable and your default speakers. If it doesn't:
   - Set **Input (capture)** to "CABLE Output" — this is where NoiseGate reads Discord's audio.
   - Set **Output (playback)** to your real speakers or headphones.
3. Make sure **Filter: ON** is enabled.
4. Click **Save Settings** so your configuration persists between launches.

### Step 5: Verify It Works

1. Join a Discord call (or play any audio through the app you configured).
2. You should hear the audio coming through your speakers — routed through NoiseGate.
3. If you hear nothing, check:
   - Is Discord's output set to CABLE Input?
   - Is NoiseGate's input set to CABLE Output?
   - Is NoiseGate's output set to your actual speakers?
   - Is the filter in Bypass mode? (Switch to DeepFilter)

---

## Using the App

### Controls

| Control | What it does |
|---------|-------------|
| **Filter: ON/OFF** | Master toggle. OFF = audio passes through untouched. |
| **Strength slider** | 0.0 = no filtering, 1.0 = maximum noise removal. Start at 1.0 and reduce if voices sound robotic. |
| **Mode: Bypass** | No processing at all — raw passthrough for testing your audio routing. |
| **Mode: STFT Only** | Runs the frequency analysis/synthesis without the neural network. Should sound identical to Bypass — useful for verifying the math is transparent. |
| **Mode: DeepFilter** | Full neural network noise removal. This is what you want for normal use. |

### Stats Panel

| Stat | What it means |
|------|--------------|
| **Pipeline: Running/Stopped** | Whether the audio processing thread is alive. |
| **Processing latency** | How long each audio frame takes to process. Should be <5ms on GPU, <20ms on CPU. |
| **Frames processed** | Total audio frames processed since launch. If this number stops increasing, something is wrong. |
| **Buffer underruns** | Times the playback needed audio but the processing thread hadn't produced it yet. Occasional underruns at startup are normal. Frequent underruns mean your CPU/GPU can't keep up. |
| **Buffer overruns** | Times captured audio was dropped because the processing thread couldn't consume it fast enough. Same implications as underruns. |

### Settings Persistence

Settings are saved to `%APPDATA%/NoiseGate/settings.toml`. This includes your device selections, filter strength, processing mode, and window state. Settings load automatically on next launch.

---

## How It Works (The Technical Version)

NoiseGate uses **DeepFilterNet3**, a state-of-the-art speech enhancement neural network, to separate speech from noise in the frequency domain.

### Audio Pipeline

1. **Capture** — Audio from VB-Cable is read via Windows WASAPI through the `cpal` library. The WASAPI callback pushes samples into a lock-free ring buffer (no allocations, no mutexes — hard real-time safe).

2. **Processing Thread** — A dedicated high-priority thread (`THREAD_PRIORITY_TIME_CRITICAL` on Windows) pulls samples from the capture ring buffer, accumulates them into 480-sample hops (10ms at 48kHz), and processes each hop through:

   - **STFT Analysis** — A 960-point FFT with Hann window and 50% overlap converts the time-domain audio into 481 frequency bins (complex-valued).

   - **ERB Feature Extraction** — The 481 frequency bins are compressed into 32 perceptual bands using an Equivalent Rectangular Bandwidth filterbank (matching the Glasberg & Moore auditory model). This is what the neural network "sees."

   - **DeepFilterNet3 Inference** — Three ONNX models run in sequence:
     - **Encoder**: Takes the ERB band energies and the complex spectrum of the lowest 96 frequency bins. Produces a latent embedding.
     - **ERB Decoder**: Produces a gain (0 to 1) for each of the 32 ERB bands. Bands dominated by noise get gains near 0.
     - **DF Decoder**: Produces complex-valued FIR filter coefficients for the lowest 96 frequency bins ("deep filtering"). This provides fine-grained spectral shaping that the coarse ERB gains can't achieve alone.

   - **Apply Gains + Deep Filtering** — ERB gains are applied to the full spectrum. DF coefficients are applied as a complex FIR filter to the low-frequency bins using a rolling buffer of recent spectra.

   - **STFT Synthesis** — Inverse FFT with overlap-add reconstructs the time-domain audio from the modified spectrum.

3. **Playback** — The processed hop is pushed into a second lock-free ring buffer. The WASAPI playback callback pulls from this buffer and sends it to your speakers.

### Latency

| Component | Time |
|-----------|------|
| VB-Cable loopback | ~5ms |
| Ring buffer + hop accumulation | ~10ms |
| STFT + inference + ISTFT | ~5ms (GPU) / ~15ms (CPU) |
| DeepFilterNet3 algorithmic lookahead | ~20ms (2 frames) |
| Playback buffer | ~5ms |
| **Total** | **~40-45ms** |

This is imperceptible for listening to someone talk. For reference, transatlantic voice calls typically have 100-150ms of latency.

### Architecture

The codebase is split into four crates with strict dependency boundaries:

- **`ng-audio`** — Audio I/O only. Knows about devices, WASAPI, and ring buffers. Knows nothing about DSP or neural networks.
- **`ng-dsp`** — Pure DSP and ML inference. No audio I/O, no GUI. Can process WAV files offline for testing.
- **`ng-pipeline`** — Connects audio to DSP. Owns the processing thread and the atomic control state shared with the GUI.
- **`ng-app`** — GUI and settings. Reads atomic stats from the pipeline, writes control changes (strength, mode, enable/disable).

The audio callbacks (capture and playback) **never allocate memory, never lock mutexes, and never block**. All they do is read/write lock-free ring buffers. The actual ML inference runs on a separate thread where allocation is fine.

---

## Building from Source

### Requirements

- Rust 1.75+ (stable)
- Windows 10/11 SDK (for WASAPI)
- CUDA Toolkit 11.8+ (optional, for GPU acceleration)

### Build

```bash
cargo build --release
```

The binary will be at `target/release/noisegate.exe`.

### ONNX Models

DeepFilterNet3 models must be placed in `models/DeepFilterNet3/`:
- `enc.onnx`
- `erb_dec.onnx`
- `df_dec.onnx`

These can be exported from the [DeepFilterNet repository](https://github.com/Rikorose/DeepFilterNet) (MIT + Apache 2.0 licensed).

---

## Troubleshooting

**No audio coming through:**
- Verify Discord output is set to "CABLE Input" (not "CABLE Output").
- Verify NoiseGate input is set to "CABLE Output" (not "CABLE Input").
- Verify NoiseGate output is set to your real speakers (not VB-Cable).
- The naming is confusing: Discord *outputs* to "CABLE **Input**", and NoiseGate *captures* from "CABLE **Output**".

**Audio sounds robotic or distorted:**
- Reduce the Strength slider (try 0.7).
- Ensure VB-Cable is set to 48000 Hz in Windows Sound Settings.
- Check that your GPU drivers are up to date if using CUDA.

**Audio cuts out intermittently:**
- Check the Buffer underruns/overruns stats in the app.
- Close CPU-intensive applications.
- If on CPU mode, consider getting a CUDA-capable GPU for faster inference.

**VB-Cable not detected:**
- Reinstall VB-Cable and restart your computer.
- Check Windows Sound Settings to confirm CABLE Input and CABLE Output appear.

**High latency:**
- ~40-45ms is expected and normal. This is imperceptible for voice conversations.
- If latency is much higher, ensure CUDA is being used (check app logs).
