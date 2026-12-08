#!/usr/bin/env python3
"""Claude Code's PreToolUse hook for shell commands (.claude/settings.json): two rules agents broke.

- Don't poll: no `sleep` or `Start-Sleep` waits on builds, harnesses or CI. Run the long command in the
  background and wait for its completion notice.
- Isolated runs: the game, the launcher and `horizon-ctl ... launch` start through
  `tools/isolated.py`, so they never write to the player's real homes.

Only the program each simple command runs is read: text in quotes, arguments and heredoc bodies never
block a command. Reads the hook's JSON on stdin; exits 2 with the reason on stderr to block the
command, 0 to allow it.
"""

import json
import re
import shlex
import sys

OPERATORS = ";&|()\n"
# Fallback split when the line is not shell (unbalanced quotes): at &&, ||, ;, | and newlines.
SEGMENTS = re.compile(r"&&|\|\||[;|\n]")
HEREDOC = re.compile(r"(?<!<)<<(?!<)-?[ \t]*(['\"]?)([A-Za-z_][A-Za-z0-9_]*)\1")
ASSIGNMENT = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")
# Words before the program: shell keywords, wrappers that run the rest of the line.
LEADING = {"exec", "env", "time", "nohup", "command", "do", "then", "else", "elif", "while", "until", "if",
           "!", "{", "}"}
PATH_SEPARATOR = re.compile(r"[/\\]")
GAME_PROGRAMS = {"horizon-client", "horizon-launcher", "horizon-game"}
POLLERS = {"sleep", "start-sleep"}


def drop_heredocs(command: str) -> str:
    """`command` without the bodies of its heredocs (`<<EOF` up to the `EOF` line)."""
    lines = command.split("\n")
    kept, i = [], 0
    while i < len(lines):
        tags = [match.group(2) for match in HEREDOC.finditer(lines[i])]
        kept.append(lines[i])
        i += 1
        for tag in tags:
            while i < len(lines) and lines[i].strip() != tag:
                i += 1
            i += 1
    return "\n".join(kept)


def segments(command: str):
    """The words of each simple command in `command`: split at operators and newlines outside
    quotes, with quotes removed and backslashes kept (Windows paths)."""
    command = drop_heredocs(command)
    lexer = shlex.shlex(command, posix=True, punctuation_chars=OPERATORS)
    lexer.whitespace = " \t\r"
    lexer.whitespace_split = True
    lexer.commenters = ""
    lexer.escape = ""
    try:
        tokens = list(lexer)
    except ValueError:  # not shell: split the old way
        return [part.split() for part in SEGMENTS.split(command)]
    result, words = [], []
    for token in tokens:
        if token and all(c in OPERATORS for c in token):
            result.append(words)
            words = []
        else:
            words.append(token)
    result.append(words)
    return result


def program(words):
    """The words from the program on: leading assignments and keywords dropped."""
    i = 0
    while i < len(words) and (ASSIGNMENT.match(words[i]) or words[i].lower() in LEADING):
        i += 1
    return words[i:]


def starts_game(words) -> bool:
    """The simple command `words` runs the game, the launcher or `horizon-ctl launch`."""
    words = program(words)
    if not words:
        return False
    name = PATH_SEPARATOR.split(words[0])[-1].lower().removesuffix(".exe")
    if name == "cargo" and "run" in words:
        return any(flag in ("-p", "--package") and package in GAME_PROGRAMS
                   for flag, package in zip(words, words[1:]))
    if name in GAME_PROGRAMS:
        return True
    return name == "horizon-ctl" and "launch" in words[1:]


def polls(words) -> bool:
    words = program(words)
    return bool(words) and words[0].lower() in POLLERS


def verdict(command: str):
    """The reason to block `command`, or None."""
    parts = segments(command)
    if any(polls(words) for words in parts):
        return ("Don't poll: no sleep loops on builds, harnesses or CI. Run the long command in the "
                "background and wait for its completion notice.")
    if "tools/isolated.py" in command.replace("\\", "/"):
        return None
    if any(starts_game(words) for words in parts):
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
