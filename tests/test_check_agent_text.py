import unittest

from tools import check_agent_text

FILES = {
    "AGENTS.md": "",
    "CLAUDE.md": "@AGENTS.md\n",
    "Cargo.toml": '[workspace]\nmembers = ["crates/horizon-core"]\n',
    "crates/horizon-core/Cargo.toml": '[package]\nname = "horizon-core"\nversion = "0.1.0"\n',
    "crates/horizon-core/src/lib.rs": "",
    "docs/layers.md": "",
    "tools/pr_ready.py": "",
    "tools/port_map/blocks.tsv": "",
}


def problems(agents, **extra):
    files = dict(FILES, **extra)
    files["AGENTS.md"] = agents
    return check_agent_text.check(set(files), files.__getitem__)


class AgentTextTest(unittest.TestCase):
    def test_text_that_resolves_passes(self):
        self.assertEqual(problems(
            "See [layers](docs/layers.md#engine). Run `python3 tools/pr_ready.py`, "
            "`cargo check -p horizon-core`, read `crates/horizon-core/src/lib.rs:12` and "
            "`tools/port_map/*.tsv`; probes go in `crates/<crate>/examples/` and `.local/`."
        ), [])

    def test_a_missing_link_target_fails(self):
        self.assertEqual(problems("[old](docs/gone.md)"), ["AGENTS.md: link to missing docs/gone.md"])

    def test_a_missing_script_path_or_glob_fails(self):
        self.assertEqual(problems("`python3 tools/old.py --x` and `docs/*.txt`"), [
            "AGENTS.md: `tools/old.py` matches nothing in the tree",
            "AGENTS.md: `docs/*.txt` matches nothing in the tree",
        ])

    def test_an_unknown_package_fails(self):
        self.assertEqual(problems("`cargo test -p horizon-gone --lib`"),
                         ["AGENTS.md: `-p horizon-gone` is not a package of the repository"])

    def test_the_root_file_has_a_byte_budget(self):
        over = "x" * (check_agent_text.BUDGETS["AGENTS.md"] + 1)
        self.assertEqual(len(problems(over)), 1)
        self.assertIn("budget", problems(over)[0])

    def test_claude_md_must_import_agents_md(self):
        files = dict(FILES, **{"CLAUDE.md": "AGENTS.md"})
        self.assertEqual(check_agent_text.check(set(files), files.__getitem__),
                         ["CLAUDE.md must be a regular file containing only `@AGENTS.md`"])
        self.assertEqual(check_agent_text.check(set(FILES), FILES.__getitem__, symlinks={"CLAUDE.md"}),
                         ["CLAUDE.md is a symlink: make it a regular file containing only `@AGENTS.md`"])

    def test_skills_are_checked_too(self):
        skill = ".claude/skills/x/SKILL.md"
        files = dict(FILES, **{skill: "run `tools/missing.py`"})
        self.assertEqual(check_agent_text.check(set(files), files.__getitem__),
                         [f"{skill}: `tools/missing.py` matches nothing in the tree"])

    def test_a_hook_script_must_exist(self):
        settings = ".claude/settings.json"
        files = dict(FILES, **{settings: '{"command": "sh \\"$CLAUDE_PROJECT_DIR/tools/gone.sh\\""}'})
        self.assertEqual(check_agent_text.check(set(files), files.__getitem__),
                         [f"{settings}: hook script tools/gone.sh is missing"])

    def test_the_repository_passes(self):
        files, symlinks = check_agent_text.tracked()
        found = check_agent_text.check(files, lambda p: (check_agent_text.ROOT / p).read_text(encoding="utf-8"),
                                       symlinks)
        self.assertEqual(found, [])


if __name__ == "__main__":
    unittest.main()
