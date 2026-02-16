#!/bin/bash
# NoiseGate Agent Status Monitor

echo "╔══════════════════════════════════════════════════════════════╗"
echo "║            NoiseGate Agent Status Dashboard                  ║"
echo "╚══════════════════════════════════════════════════════════════╝"
echo ""

# Task summary
echo "📋 TASK BOARD STATUS"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
cd /data/noisegate/.agents/

unclaimed=$(grep -c '^\- \[ \]' TASKS.md 2>/dev/null || echo 0)
in_progress=$(grep -c '^\- \[>\]' TASKS.md 2>/dev/null || echo 0)
completed=$(grep -c '^\- \[✓\]' TASKS.md 2>/dev/null || echo 0)
blocked=$(grep -c '^\- \[✗\]' TASKS.md 2>/dev/null || echo 0)

echo "  Unclaimed:    $unclaimed tasks"
echo "  In Progress:  $in_progress tasks"
echo "  Completed:    $completed tasks"
echo "  Blocked:      $blocked tasks"
echo ""

# Active tasks
echo "🔥 ACTIVE TASKS (In Progress)"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
grep -A 2 '^\- \[>\]' TASKS.md 2>/dev/null | head -10 || echo "  (none)"
echo ""

# Handoffs
echo "🤝 PENDING HANDOFFS"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
grep '^\[ \]' HANDOFFS.md 2>/dev/null || echo "  (none)"
echo ""

# Recent git activity
echo "📝 RECENT COMMITS"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
cd /data/noisegate
git log --oneline -5 --all 2>/dev/null | sed 's/^/  /'
echo ""

# Agent sessions
echo "🤖 AGENT SESSIONS"
echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
if command -v openclaw &> /dev/null; then
    openclaw sessions list 2>/dev/null | grep -E '(orchestrator|engineer|bug-hunter|quality-analyst)' | sed 's/^/  /' || echo "  (no agent sessions active)"
else
    echo "  (openclaw CLI not available)"
fi
echo ""

echo "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo "Run: watch -n 30 /data/noisegate/.agents/status.sh"
echo "For live updates every 30 seconds"
