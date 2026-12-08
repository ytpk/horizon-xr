import os
import tempfile
import unittest
from pathlib import Path

from tools import agent_hooks, isolated


class AgentHookTest(unittest.TestCase):
    def blocked(self, command):
        return agent_hooks.verdict(command) is not None

    def test_sleep_polling_is_blocked(self):
        for command in ("sleep 30 && tail build.log", "until grep -q done log; do sleep 5; done",
                        "Start-Sleep -Seconds 10; Get-Content out.txt"):
            self.assertTrue(self.blocked(command), command)

    def test_starting_the_game_outside_the_wrapper_is_blocked(self):
        for command in ("target/fast/horizon-ctl --socket ctl.sock launch --world W --offscreen",
                        "cargo run --profile fast -p horizon-client -- --world T",
                        "./target/fast/horizon-client --world W",
                        "target\\release\\horizon-launcher.exe"):
            self.assertTrue(self.blocked(command), command)

    def test_the_wrapper_builds_and_reads_are_allowed(self):
        for command in ("python3 tools/isolated.py -- target/fast/horizon-ctl --socket ctl.sock launch --world W",
                        "cargo build --profile fast -p horizon-game",
                        "cargo clippy -p horizon-client --all-targets -- -D warnings",
                        "cargo test -p horizon-client --lib",
                        "target/fast/horizon-ctl --socket ctl.sock state",
                        "grep -rn horizon-client crates/horizon-client/Cargo.toml",
                        "python3 tools/sleep_stats.py"):
            self.assertFalse(self.blocked(command), command)

    def test_quotes_and_heredocs_are_not_commands(self):
        # A grep alternation's `\|` once split the line into a "command" named horizon-game.
        for command in ("grep -n 'horizon-quest\\|horizon-game' tools/layers.json",
                        "echo 'done; horizon-client --world W'",
                        'git commit -m "Stop polling: no sleep 5 loops"',
                        "python - <<'EOF'\nhorizon-client --world W\nsleep 5\nEOF\necho ok"):
            self.assertFalse(self.blocked(command), command)

    def test_every_command_of_a_line_is_read(self):
        for command in ("cd x && target/fast/horizon-client --world W",
                        "cd x\ntarget/fast/horizon-client --world W",
                        "cat <<EOF > notes\ntext\nEOF\nCARGO_TARGET_DIR=t cargo run -p horizon-game",
                        '& "C:\\games\\horizon-client.exe" --world W',
                        "if true; then sleep 3; fi"):
            self.assertTrue(self.blocked(command), command)


class IsolatedRunTest(unittest.TestCase):
    def test_every_home_is_inside_the_scratch_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            env = isolated.isolated_env(home, base={"PATH": "x", "HORIZON_HOME": "/real/home"})
            for name in isolated.HOMES:
                self.assertTrue(Path(env[name]).is_dir(), name)
                self.assertEqual(Path(env[name]).parent, home, name)
            # The rest is the environment every tool's game run gets.
            self.assertEqual(env["HORIZON_LAUNCHER_NO_SELF_UPDATE"], "1")
            self.assertEqual(env["PATH"], "x")

    def test_the_command_runs_in_the_scratch_game_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out.txt"
            code = isolated.main(["--home", tmp, "--", "python", "-c",
                                  f"import os; open(r'{out}', 'w').write(os.getcwd() + '|' + os.environ['HORIZON_HOME'])"])
            self.assertEqual(code, 0)
            cwd, horizon_home = out.read_text().split("|")
            self.assertEqual(Path(cwd).resolve(), (Path(tmp) / "game").resolve())
            self.assertEqual(Path(horizon_home).resolve(), (Path(tmp) / "horizon").resolve())

    def test_a_relative_program_path_is_resolved_from_the_caller(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "bin").mkdir()
            (Path(tmp) / "bin" / "tool").write_text("")
            resolved = isolated.program(["bin/tool", "--x"], Path(tmp))
            self.assertEqual(Path(resolved[0]), (Path(tmp) / "bin" / "tool").resolve())
            self.assertEqual(isolated.program(["python", "-V"], Path(tmp)), ["python", "-V"])


if __name__ == "__main__":
    unittest.main()
