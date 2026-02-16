# Engineer Heartbeat Tasks

Check these every heartbeat (~2-4 hours):

1. **Check TASKS.md** for unclaimed critical path items
   - Pick highest priority unclaimed task
   - Change `[ ]` to `[>]` and add your name + timestamp
   - Create a git branch: `agent/engineer/feature-name`

2. **Make progress** on current task
   - Code, test locally, commit frequently
   - If stuck >2 hours, document issue in HANDOFFS.md and ask orchestrator
   - Keep TASKS.md updated with progress notes

3. **When done:**
   - Push branch, create PR
   - Update TASKS.md: `[>]` → `[✓]`
   - Add handoff to HANDOFFS.md:
     ```
     [ ] Engineer → QA: PR #X ready for testing
       - [timestamp] Description of what was built
       - [timestamp] Test cases to verify
     ```

4. **Check HANDOFFS.md** for QA feedback
   - If bounced back, fix issues and re-submit
   - If approved, celebrate and pick next task

5. **Review Bug Hunter findings**
   - If a reported bug is in your code, claim and fix it
