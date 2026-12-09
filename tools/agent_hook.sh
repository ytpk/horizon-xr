#!/bin/sh
# Claude Code's PreToolUse hook for shell commands (.claude/settings.json): runs tools/agent_hooks.py
# with the first name that is a working Python 3. Git for Windows can put a `python3` on PATH that is
# only the Microsoft Store stub. The hook's event arrives on stdin and is handed on unchanged.
event=$(cat)
for py in python3 python py; do
    if "$py" -c "import sys; sys.exit(sys.version_info < (3,))" >/dev/null 2>&1; then
        printf '%s' "$event" | "$py" "$(dirname "$0")/agent_hooks.py"
        exit $?
    fi
done
exit 0
