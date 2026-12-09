#!/usr/bin/env python3
"""Check the text agents load: it must resolve against the tree and stay within its budget.

Agents read AGENTS.md (CLAUDE.md imports it), the skills in .claude/skills/ and the reviewer and pull
request templates on every task. A stale path, script or crate name in them costs every session a
detour, and the root file is paid for in every context window. The check fails on:
- CLAUDE.md not being the one-line import `@AGENTS.md` (a symlink is checked out as a nine-byte text
  file on Windows without symlink support, so Claude Code would load the word "AGENTS.md" and nothing else);
- a relative Markdown link whose file does not exist;
- a backquoted repository path (`tools/x.py`, `crates/a/src/b.rs:12`, `docs/*.md`) that matches nothing;
- `-p <package>` naming no Cargo package of the repository;
- a hook script in .claude/settings.json (`$CLAUDE_PROJECT_DIR/...`) that does not exist;
- a file over its byte budget (BUDGETS). Raising a budget is a reviewed edit of this file.

    python3 tools/check_agent_text.py
"""

import fnmatch
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Bytes. The root file is in every agent's context; skills and templates load when they apply. The
# root's budget follows the 2026-12-08 ablation: a 432-byte root did as well as 23-27 KB ones with fewer
# tokens, so a rule earns a line here only when no check can catch it.
BUDGETS = {
    "AGENTS.md": 1024,
    ".claude/skills/*/SKILL.md": 6 * 1024,
    ".github/pull_request_template.md": 4 * 1024,
    ".coderabbit.yaml": 4 * 1024,
    ".claude/settings.json": 2 * 1024,
}
CLAUDE_IMPORT = "@AGENTS.md"
# Top-level folders whose backquoted paths must exist; anything else (`.local/`, `game/x.rs`, `~/...`)
# is outside the tree or relative to a crate and is not checked.
TREE_DIRS = ("tools/", "crates/", "docs/", "tests/", "mods/", "launcher/", "packaging/", "xtask/",
             ".github/", ".githooks/", ".claude/", "third_party/", "benchmarks/")
# Placeholders mark a path pattern, not a path.
PLACEHOLDER = re.compile(r"[<>…{}]|\.\.\.")
LINK = re.compile(r"(?<!!)\[[^\]]*\]\(([^)\s]+)\)")
CODE = re.compile(r"`([^`\n]+)`")
PACKAGE_ARG = re.compile(r"(?:^|\s)-p\s+([A-Za-z0-9_-]+)")
LINE_SUFFIX = re.compile(r":\d+(?:-\d+)?$")
# A script a Claude Code hook runs (.claude/settings.json).
HOOK_PATH = re.compile(r"\$CLAUDE_PROJECT_DIR/([^\"'\s\\]+)")


def agent_files(files):
    """The agent-facing files among the repository's tracked `files`, with their budget patterns."""
    out = []
    for path in sorted(files):
        for pattern in BUDGETS:
            if fnmatch.fnmatchcase(path, pattern):
                out.append(path)
                break
    return out


def packages(files, read):
    """Every `[package] name` of a tracked Cargo.toml."""
    names = set()
    for path in files:
        if path == "Cargo.toml" or path.endswith("/Cargo.toml"):
            match = re.search(r'^\[package\][^\[]*?^name\s*=\s*"([^"]+)"', read(path), re.M | re.S)
            if match:
                names.add(match.group(1))
    return names


def exists(path, files, dirs):
    path = LINE_SUFFIX.sub("", path.rstrip("/"))
    if any(c in path for c in "*?["):
        return any(fnmatch.fnmatchcase(f, path) for f in files)
    return path in files or path in dirs


def check_text(path, text, files, dirs, names):
    """Problems in one agent-facing file."""
    problems = []
    base = path.rsplit("/", 1)[0] + "/" if "/" in path else ""
    for match in LINK.finditer(text):
        target = match.group(1).split("#", 1)[0]
        if not target or re.match(r"[a-z]+:", target) or PLACEHOLDER.search(target):
            continue
        parts = []
        for part in (base + target).split("/"):
            if part == "..":
                if parts:
                    parts.pop()
            elif part not in ("", "."):
                parts.append(part)
        if not exists("/".join(parts), files, dirs):
            problems.append(f"{path}: link to missing {target}")
    for match in CODE.finditer(text):
        code = match.group(1).strip()
        for token in code.split():
            token = token.strip("'\",;()")
            if token.startswith(TREE_DIRS) and not PLACEHOLDER.search(token):
                if not exists(token, files, dirs):
                    problems.append(f"{path}: `{token}` matches nothing in the tree")
        for name in PACKAGE_ARG.findall(code):
            if name not in names:
                problems.append(f"{path}: `-p {name}` is not a package of the repository")
    for match in HOOK_PATH.finditer(text):
        if not exists(match.group(1), files, dirs):
            problems.append(f"{path}: hook script {match.group(1)} is missing")
    for pattern, budget in BUDGETS.items():
        if fnmatch.fnmatchcase(path, pattern) and len(text.encode("utf-8")) > budget:
            problems.append(f"{path}: {len(text.encode('utf-8'))} bytes, over its {budget}-byte budget")
    return problems


def check_claude_md(read, files):
    if "CLAUDE.md" not in files:
        return ["CLAUDE.md is missing: it must contain the line `@AGENTS.md`"]
    if read("CLAUDE.md").strip() != CLAUDE_IMPORT:
        return ["CLAUDE.md must be a regular file containing only `@AGENTS.md`"]
    return []


def check(files, read, symlinks=()):
    dirs = {"/".join(f.split("/")[:i]) for f in files for i in range(1, f.count("/") + 1)}
    names = packages(files, read)
    problems = []
    if "CLAUDE.md" in symlinks:
        problems.append("CLAUDE.md is a symlink: make it a regular file containing only `@AGENTS.md`")
    else:
        problems += check_claude_md(read, files)
    for path in agent_files(files):
        problems += check_text(path, read(path), files, dirs, names)
    return problems


def tracked():
    out = subprocess.run(["git", "-C", str(ROOT), "ls-files", "-s"], capture_output=True, text=True,
                         check=True).stdout
    files, symlinks = set(), set()
    for line in out.splitlines():
        meta, path = line.split("\t", 1)
        files.add(path)
        if meta.startswith("120000"):
            symlinks.add(path)
    return files, symlinks


def main():
    files, symlinks = tracked()
    problems = check(files, lambda p: (ROOT / p).read_text(encoding="utf-8"), symlinks)
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        print(f"check_agent_text: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    print("check_agent_text: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
