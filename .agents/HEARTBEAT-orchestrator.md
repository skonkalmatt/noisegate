# Orchestrator Heartbeat Tasks

Check these every heartbeat (~30 min):

1. **Check for blockers** in HANDOFFS.md
   - If any task marked `[>]` for >4 hours, ping responsible agent
   - If blocked, reassign or get human input

2. **Review completed work** in HANDOFFS.md
   - If QA approved, merge PR and update TASKS.md to `[✓]`
   - If failed QA, move back to engineer with feedback

3. **Prioritize new bugs** from Bug Hunter
   - Add to TASKS.md in priority order
   - Mark critical bugs as blocking other work

4. **Update ROADMAP.md** if priorities changed
   - User feedback? Shift focus.
   - Phase complete? Move to next phase.

5. **Daily standup** (once per day)
   - Create `.reviews/YYYY-MM-DD.md` with:
     - What shipped today
     - What's blocked
     - Plan for tomorrow
