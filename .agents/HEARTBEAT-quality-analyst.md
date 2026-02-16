# QA Heartbeat Tasks

Check these every heartbeat (~3-5 hours):

1. **Check HANDOFFS.md** for new work
   - Look for `[ ] Engineer → QA: PR #X ready`
   - Claim it by changing to `[>] Engineer → QA: ...`

2. **Test the PR**
   - Checkout the branch: `git checkout agent/engineer/branch-name`
   - Build and run: `cargo build --release && target/release/noisegate.exe`
   - Follow test cases from engineer's handoff notes
   - Also test:
     - Does it break existing functionality?
     - Edge cases engineer might have missed?
     - Performance (latency, CPU usage, memory leaks)

3. **Document results**
   - Update HANDOFFS.md with verdict:
     ```
     [✓] Engineer → QA: PR #X approved
       - [timestamp] Tested on Windows 11, GTX 3060
       - All test cases pass
       - No regressions found
       - Ready for merge
     ```
   OR:
     ```
     [✗] Engineer → QA: PR #X needs fixes
       - [timestamp] Issue 1: Audio cuts out when X
       - Issue 2: UI freezes if Y
       - Bouncing back to engineer
     ```

4. **Notify orchestrator**
   - If approved: Add to HANDOFFS.md: `[ ] QA → Orchestrator: PR #X ready to merge`
   - If failed: Move back to engineer's queue

5. **Regression testing** (after any merge)
   - Pull latest main
   - Run through core user flow:
     1. Install/launch app
     2. Configure Discord → VB-Cable → NoiseGate
     3. Join voice call, verify filtering works
     4. Test Bypass/STFT/DeepFilter modes
   - If anything broke, urgent bug to TASKS.md
