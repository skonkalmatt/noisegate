# NoiseGate Task Board

Status key: `[ ]` = unclaimed | `[>]` = in progress | `[✓]` = done | `[✗]` = blocked

---

## 🚨 CRITICAL PATH (Phase 1 - MVP)

### Build & Run
- [>] **Engineer (Agent Engineer @ 2026-02-15 22:29 ET):** Pivot to cross-platform: build + run on Linux using `cpal` (no WASAPI-only assumptions)
  - Confirm `cpal` is the only audio I/O surface (no direct WASAPI bindings)
  - `cargo build --release` in the Linux container
  - Run the app on Linux with a basic passthrough pipeline (even before DeepFilter)
  - Document how to select input/output devices on Linux
  - Document any build errors
  - Verify ONNX models are present in `models/DeepFilterNet3/` (or stub DSP if not yet wired)
  - If build succeeds, run the binary and capture logs / screenshots
  - **Due:** Next heartbeat
  - **Definition of Done:** Binary runs without crashing on Linux; audio device enumeration works
  - **Status:** Unblocked by pivot (Linux is now the primary dev environment)

- [ ] **QA:** Once engineer confirms build works, test basic audio flow
  - Set up VB-Cable → NoiseGate → speakers
  - Play a YouTube video through VB-Cable
  - Verify audio comes through cleanly
  - Test Bypass vs DeepFilter modes
  - **Due:** After engineer completes above
  - **Definition of Done:** Audio routing works end-to-end

### Discord Integration
- [ ] **Engineer:** Test with real Discord audio
  - Join a Discord voice call
  - Configure Discord output → CABLE Input
  - Verify NoiseGate processes the voice audio
  - Test with a partner eating chips/typing/breathing heavily
  - **Due:** After basic audio flow works
  - **Definition of Done:** Can hear filtered Discord audio, noises reduced

### Critical Bugs
- [ ] **Bug Hunter:** Smoke test the release build
  - Try to crash it (spam buttons, change devices mid-playback, etc.)
  - Test on both CUDA and CPU modes
  - Log any crashes, audio glitches, or UI freezes
  - **Due:** After release build exists
  - **Definition of Done:** List of showstopper bugs documented

---

## 📋 BACKLOG (Phase 1 - Nice to Have)

- [ ] **Engineer:** Add "Test Audio" button to verify routing without Discord
- [ ] **Engineer:** Save/restore window position and size
- [ ] **Bug Hunter:** Test with multiple voice apps (Zoom, Teams, Steam voice)
- [ ] **QA:** Benchmark latency across different GPUs/CPUs

---

## ✅ COMPLETED

(none yet)

---

## 🚫 BLOCKED

(none yet - if something blocks you, move it here with reason)
