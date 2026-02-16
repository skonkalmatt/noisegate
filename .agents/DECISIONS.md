# NoiseGate Decision Log

Why we chose X over Y. Prevents relitigating past decisions.

---

## 2026-02-15: Initial Team Setup

**Decision:** Use file-based coordination (TASKS.md, HANDOFFS.md) instead of message-passing.

**Reasoning:**
- Async-friendly (agents work at different cadences)
- Auditable (can see full history in git)
- Simple (just read/write markdown)
- Human-readable (founder can check status anytime)

**Trade-off:** Slightly more latency than real-time messaging, but agents don't need real-time for development work.

---

## 2026-02-15: Phase 1 Focus

**Decision:** Ship working MVP before polish/features.

**Reasoning:**
- Founder needs to use the product NOW (real need)
- Can't market what doesn't work
- Feedback requires working product
- Premature optimization wastes time

**Target:** Savya can filter Discord audio by end of week, even if UI is rough.

---

## 2026-02-15: Cross-platform Pivot (Linux-first dev)

**Decision:** Pivot to cross-platform audio I/O via `cpal`; develop and test in Linux container.

**Reasoning:**
- Agents run in a Linux container and cannot validate a WASAPI-only build
- `cpal` abstracts audio backends across Windows/Linux/macOS
- Enables faster iteration and testing immediately
- Keeps DSP logic portable and unit-testable

**Implementation rules:**
- Audio I/O must go through `cpal` only (no direct WASAPI calls)
- DSP logic lives in a platform-independent module
- Pipeline layer connects I/O ↔ DSP with clear boundaries

