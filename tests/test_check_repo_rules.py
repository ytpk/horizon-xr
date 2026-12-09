import unittest

from tools import check_repo_rules

TREE = {
    "crates/horizon-core/src/lib.rs",
    "tools/pr_ready.py",
    "tools/test_mob_ai_parity.py",
    "tests/test_bench.py",
    "mods/horizon/src/test/java/dev/horizonlab/parity/VanillaMobAiOracle.java",
}


class RepoRulesTest(unittest.TestCase):
    def test_dev_tools_in_their_folders_pass(self):
        self.assertEqual(check_repo_rules.check(TREE, base_files=TREE), [])

    def test_a_crates_own_tools_folder_holds_dev_tools(self):
        self.assertEqual(check_repo_rules.check(TREE | {"crates/horizon-protocol/tools/audit.py"}), [])

    def test_only_the_crate_maps_manifests_need_a_description(self):
        files = {"crates/a/Cargo.toml", "launcher/Cargo.toml", "crates/a/tools/gen/Cargo.toml",
                 "tests/view-mod/Cargo.toml", "docs/modding/examples/hello/Cargo.toml",
                 "third_party/wgpu-core/Cargo.toml", "Cargo.toml"}
        self.assertEqual(check_repo_rules.crate_manifests(files),
                         ["crates/a/Cargo.toml", "launcher/Cargo.toml"])

    def test_python_or_java_beside_the_game_fails(self):
        problems = check_repo_rules.check(TREE | {"crates/horizon-client/build_helper.py",
                                                  "packaging/quest/Exporter.java"})
        self.assertEqual([p.split(":")[0] for p in problems],
                         ["crates/horizon-client/build_helper.py", "packaging/quest/Exporter.java"])

    def test_removing_or_renaming_a_harness_or_oracle_fails(self):
        renamed = (TREE - {"tools/test_mob_ai_parity.py",
                           "mods/horizon/src/test/java/dev/horizonlab/parity/VanillaMobAiOracle.java"}
                   | {"tools/test_mobs_parity.py"})
        problems = check_repo_rules.check(renamed, base_files=TREE)
        self.assertEqual([p.split(":")[0] for p in problems], [
            "mods/horizon/src/test/java/dev/horizonlab/parity/VanillaMobAiOracle.java",
            "tools/test_mob_ai_parity.py",
        ])

    def test_adding_a_harness_passes(self):
        self.assertEqual(check_repo_rules.check(TREE | {"tools/test_sculk_parity.py"}, base_files=TREE), [])

    def test_a_crate_without_a_description_fails(self):
        manifests = {
            "Cargo.toml": '[workspace]\nmembers = ["crates/a", "crates/b"]\n',
            "crates/a/Cargo.toml": '[package]\nname = "a"\ndescription = "The a"\n\n[dependencies]\n',
            "crates/b/Cargo.toml": '[package]\nname = "b"\n\n[dependencies]\ndescription = "not the package"\n',
        }
        self.assertEqual([p.split(":")[0] for p in check_repo_rules.check(TREE, manifests=manifests)],
                         ["crates/b/Cargo.toml"])

    def test_the_repository_passes(self):
        files = check_repo_rules.git_files("ls-files")
        self.assertEqual(check_repo_rules.check(files, manifests=check_repo_rules.manifests(files)), [])


if __name__ == "__main__":
    unittest.main()
