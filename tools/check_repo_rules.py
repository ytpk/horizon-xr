#!/usr/bin/env python3
"""Check three of the repository's rules that used to live only in AGENTS.md.

- Everything players run is Rust: Python and Java files live only where dev tools and harnesses do
  (DEV_TOOL_DIRS). A script anywhere else would ship or run beside the game.
- Parity harnesses and vanilla oracles are the specification: with --base, a branch that deletes one
  (`tools/test_*_parity.py`, the `Vanilla*Oracle.java` oracles) fails. Renaming one is deleting it.
- Every crate says what it owns in its Cargo.toml `description`: that, not a table in a doc, is the
  crate map (`cargo metadata --no-deps`, or the manifests).

    python3 tools/check_repo_rules.py                     # file locations
    python3 tools/check_repo_rules.py --base origin/main  # and no harness or oracle removed since the base
"""

import argparse
import fnmatch
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEV_TOOL_DIRS = ("tools/", "tests/", "mods/")
DEV_LANGUAGES = ("*.py", "*.java")
HARNESSES = ("tools/test_*_parity.py", "mods/horizon/src/test/java/dev/horizonlab/parity/Vanilla*Oracle.java")


def misplaced(files):
    """Python or Java files outside the dev-tool folders (a crate's own `tools/` is one)."""
    return sorted(f for f in files
                  if any(fnmatch.fnmatchcase(f.rsplit("/", 1)[-1], p) for p in DEV_LANGUAGES)
                  and not f.startswith(DEV_TOOL_DIRS) and not re.match(r"crates/[^/]+/tools/", f))


def harnesses(files):
    return {f for f in files if any(fnmatch.fnmatchcase(f, p) for p in HARNESSES)}


def removed_harnesses(base_files, files):
    return sorted(harnesses(base_files) - harnesses(files))


def undescribed(manifests):
    """The package manifests (path -> text) without a `description`."""
    out = []
    for path, text in sorted(manifests.items()):
        package = re.search(r"^\[package\]\s*$(.*?)(?=^\[|\Z)", text, re.M | re.S)
        if package and not re.search(r"^description\s*=", package.group(1), re.M):
            out.append(path)
    return out


def check(files, base_files=None, manifests=None):
    problems = [f"{f}: Python and Java live in {', '.join(DEV_TOOL_DIRS)} only (players run Rust)"
                for f in misplaced(files)]
    problems += [f"{f}: give the package a `description` (what the crate owns)" for f in undescribed(manifests or {})]
    if base_files is not None:
        problems += [f"{f}: a parity harness or oracle was removed; it pins vanilla behaviour, keep it"
                     for f in removed_harnesses(base_files, files)]
    return problems


def crate_manifests(files):
    """The crate map's manifests: each crate in `crates/` and the launcher. Vendored code, test
    fixtures, example mods and a crate's own dev tools are not crates of the map."""
    return sorted(f for f in files if re.fullmatch(r"(crates/[^/]+|launcher)/Cargo\.toml", f))


def manifests(files):
    """The crate map's manifests (path -> text)."""
    return {f: (ROOT / f).read_text(encoding="utf-8") for f in crate_manifests(files)}


def git_files(*args):
    out = subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True, check=True).stdout
    return {line for line in out.splitlines() if line}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--base", help="also fail on harnesses or oracles removed since this commit")
    args = parser.parse_args()
    files = git_files("ls-files")
    base_files = git_files("ls-tree", "-r", "--name-only", args.base) if args.base else None
    problems = check(files, base_files, manifests(files))
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        print(f"check_repo_rules: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    print("check_repo_rules: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
