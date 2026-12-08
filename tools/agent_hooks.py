#!/usr/bin/env python3
"""Claude Code's PreToolUse hook for shell commands (.claude/settings.json): two rules agents broke.

- Don't poll: no `sleep` or `Start-Sleep` waits on builds, harnesses or CI. Run the long command in the
  background and wait for its completion notice.
- Isolated runs: the game, the launcher and `horizon-ctl ... launch` start through
  `tools/isolated.py`, so they never write to the player's real homes.

Reads the hook's JSON on stdin; exits 2 with the reason on stderr to block the command, 0 to allow it.
"""

import json
import re
import sys

POLL = re.compile(r"(?:^|[\s;&|(])(?:sleep\s+\d|Start-Sleep\b)", re.I)
# One command of a shell line: split at &&, ||, ;, | and newlines.
SEGMENTS = re.compile(r"&&|\|\||[;|\n]")
# Leading environment assignments, `exec` and PowerShell's call operator.
PREFIX = re.compile(r"^(?:[A-Za-z_][A-Za-z0-9_]*=\S*\s+|exec\s+|&\s+)+")
PATH_SEPARATOR = re.compile(r"[/\\]")
GAME_PROGRAMS = {"horizon-client", "horizon-launcher", "horizon-game"}
CARGO_RUN = re.compile(r"^cargo\s+run\b.*\s-p\s+horizon-(?:client|game|launcher)\b")


def starts_game(segment: str) -> bool:
    """`segment` runs the game, the launcher or `horizon-ctl launch`."""
    segment = PREFIX.sub("", segment.strip())
    if not segment:
        return False
    if CARGO_RUN.search(segment):
        return True
    words = segment.split()
    name = PATH_SEPARATOR.split(words[0].strip("'\""))[-1].lower().removesuffix(".exe")
    if name in GAME_PROGRAMS:
        return True
    return name == "horizon-ctl" and "launch" in words[1:]


def verdict(command: str):
    """The reason to block `command`, or None."""
    if POLL.search(command):
        return ("Don't poll: no sleep loops on builds, harnesses or CI. Run the long command in the "
                "background and wait for its completion notice.")
    if "tools/isolated.py" in command.replace("\\", "/"):
        return None
    if any(starts_game(segment) for segment in SEGMENTS.split(command)):
        return ("Start the game, the launcher or `horizon-ctl launch` through `python3 tools/isolated.py -- "
                "<command>` so saves, logs and settings stay out of the player's real homes.")
    return None


def main() -> int:
    try:
        event = json.load(sys.stdin)
    except ValueError:
        return 0
    command = (event.get("tool_input") or {}).get("command") or ""
    reason = verdict(command)
    if reason:
        print(reason, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
