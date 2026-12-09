#!/usr/bin/env python3
"""Run the game, the launcher or horizon-ctl by hand, away from real player data.

The environment is `lab.game_env`'s (the one every tool and harness uses: no audio, no self-update, no
Discord) with every home in one scratch folder that stays after the command: the game's home (logs,
crash reports, telemetry consent, recordings), the launcher's home with its trash, clipboard and
desktop, and the XDG folders. The command runs from `<scratch>/game`, so saves, options.txt and caches
land there and not in the repository. A relative program path is resolved from where you call this.
Build first: `cargo run` needs the repository as its folder.

    python3 tools/isolated.py -- target/fast/horizon-ctl --socket "$PWD/ctl.sock" launch --world W --offscreen --wait
    python3 tools/isolated.py --home /tmp/h -- target/fast/horizon-client --world W   # reuse a scratch home
"""

import argparse
import subprocess
import sys
import tempfile
from pathlib import Path

try:
    from tools import lab  # imported from the repository root (the tests)
except ImportError:
    import lab  # run as a script: its own folder is first on sys.path

HOMES = {
    "HORIZON_HOME": "horizon",
    "HORIZON_LAUNCHER_HOME": "launcher",
    "XDG_DATA_HOME": "xdg-data",
    "XDG_CONFIG_HOME": "xdg-config",
    "HORIZON_LAUNCHER_TRASH": "trash",
    "HORIZON_LAUNCHER_CLIPBOARD": "clipboard",
    "HORIZON_LAUNCHER_DESKTOP": "desktop",
}


def isolated_env(home: Path, base=None) -> dict:
    """`lab.game_env(base)` with every home inside `home` (created), whatever `base` had for them."""
    folders = {}
    for name, folder in HOMES.items():
        path = home / folder
        path.mkdir(parents=True, exist_ok=True)
        folders[name] = path
    return lab.game_env(base, **folders)


def program(command: list, cwd: Path) -> list:
    """The command with a relative program path made absolute from `cwd`."""
    first = Path(command[0])
    if not first.is_absolute() and len(first.parts) > 1 and (cwd / first).exists():
        return [str((cwd / first).resolve()), *command[1:]]
    return command


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--home", type=Path, help="scratch folder to use (default: a new temporary one)")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- then the command")
    args = parser.parse_args(argv)
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("give the command after --")
    home = (args.home or Path(tempfile.mkdtemp(prefix="horizon-run-"))).resolve()
    game = home / "game"
    game.mkdir(parents=True, exist_ok=True)
    print(f"isolated: scratch home {home}", file=sys.stderr)
    return subprocess.call(program(command, Path.cwd()), env=isolated_env(home), cwd=game)


if __name__ == "__main__":
    sys.exit(main())
