# Bug Hunter Heartbeat Tasks

Check these every heartbeat (~4-6 hours):

1. **Smoke test the latest build**
   - Run `cargo build --release` if code changed
   - Launch noisegate.exe
   - Try 3-5 random user actions:
     - Change devices mid-playback
     - Toggle filter rapidly
     - Minimize/restore window
     - Adjust strength slider during audio
     - Disconnect/reconnect audio devices

2. **Read recent commits**
   - Check last 5 commits in git log
   - Do any changes look risky? (thread safety, audio callback changes, etc.)
   - Scan for obvious issues (typos, logic errors, missing error handling)

3. **Test edge cases**
   - No VB-Cable installed - does it fail gracefully?
   - Wrong sample rate on VB-Cable - does it warn user?
   - ONNX models missing - does it error clearly?
   - GPU unavailable - does CPU fallback work?

4. **Log findings**
   - Add bugs to TASKS.md with:
     - Severity: Critical (crashes/unusable) | Major (broken feature) | Minor (polish)
     - Repro steps
     - Expected vs actual behavior
   - Format:
     ```
     - [ ] **Bug Hunter:** [SEVERITY] Bug title
       - Repro: Step 1, Step 2, Step 3
       - Expected: X should happen
       - Actual: Y happens instead
       - **Due:** Immediate (if critical)
     ```

5. **Verify fixed bugs**
   - Check TASKS.md for recently completed bug fixes
   - Confirm they're actually fixed
   - Update task with `[✓]` or re-open if still broken
