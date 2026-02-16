# NoiseGate Roadmap

**Mission:** Ship a working cross-platform app (Linux dev + Windows/Mac support) that filters Discord audio in real-time so Savya can use it today.

## Phase 1: MVP - User Can Actually Use It (THIS WEEK)
**Goal:** Savya runs it locally on Linux first (in-container dev), then we package for Windows/Mac. The core pipeline works end-to-end and audibly reduces mouth/chewing noise.

Priority order:
1. **Verify build works on Linux** - Can we compile and run the current codebase in the container?
2. **Test on real Discord audio** - Does it actually filter mouth noises/chewing?
3. **Fix show-stoppers** - Crashes, audio dropouts, unusable latency
4. **Simple installer** - One-click setup (no "cargo build" for end user)
5. **Docs that work** - Setup guide tested by a human who's never used it

## Phase 2: Polish (NEXT WEEK)
1. Reduce latency to <30ms if possible
2. Auto-detect VB-Cable (no manual device selection)
3. System tray icon + minimize to tray
4. Preset strength levels (Light/Medium/Heavy filtering)

## Phase 3: Marketing Prep (WEEK 3)
1. Branding - logo, icon, app name locked in
2. Demo video showing before/after
3. Landing page
4. Distribution (GitHub releases + maybe itch.io)

## Phase 4: TikTok Launch (WEEK 4+)
- Marketing team gets spun up
- Viral content strategy
- User testimonials
- Growth hacking

---

## Current Status: Phase 1, Step 1
**Blocker:** Need to verify the build actually works and test on real Discord audio.
**Next Action:** Engineer should attempt a release build and document any issues.
