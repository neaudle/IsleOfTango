"""Check that bare test names resolve to the full path Validation runs with --exact."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("test_path", Path(__file__).with_name("test-path.py"))
test_path = importlib.util.module_from_spec(spec)
spec.loader.exec_module(test_path)


class TestPathTests(unittest.TestCase):
    def test_top_level_test_in_a_binary_module_keeps_its_module(self):
        name = "watch_layout_leaves_the_subject_camera_story_and_full_panel_options_unchanged"
        self.assertEqual(test_path.scenarios(name), [["sim_preview", "bin:sim_preview", f"panel::{name}"]])

    def test_known_scenarios_resolve_to_their_documented_paths(self):
        for name, want in [
            ("freight_incident_targets", ["sim_preview", "lib", "incidents::tests::freight_incident_targets"]),
            ("the_shipped_tree_assembles", ["sim_core", "lib", "layout::tree::tests::the_shipped_tree_assembles"]),
            ("calendar_shows_sim_day_and_season_across_years",
             ["sim_preview", "bin:sim_preview", "panel::tests::calendar_shows_sim_day_and_season_across_years"]),
        ]:
            self.assertEqual(test_path.scenarios(name), [want])

    def test_path_attributes_inline_modules_and_integration_targets(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "crates/demo/src"
            (src / "inner").mkdir(parents=True)
            (root / "crates/demo/tests").mkdir()
            (root / "crates/demo/Cargo.toml").write_text("[package]\nname='demo'\n")
            (src / "lib.rs").write_text("pub mod inner;\n")
            (src / "inner.rs").write_text("mod deep;\n#[cfg(test)]\nmod tests {\n    #[test]\n    #[ignore]\n    fn slow() {}\n}\n")
            (src / "inner/deep.rs").write_text("#[test]\nfn deep_one() {}\nfn not_a_test() {}\n")
            (root / "crates/demo/tests/flow.rs").write_text('#[path = "../src/inner/deep.rs"]\nmod shared;\n')
            self.assertEqual(test_path.scenarios("slow", root), [["demo", "lib", "inner::tests::slow"]])
            self.assertEqual(
                test_path.scenarios("deep_one", root),
                [["demo", "lib", "inner::deep::deep_one"], ["demo", "flow", "shared::deep_one"]],
            )
            self.assertEqual(test_path.scenarios("tests::slow", root), [["demo", "lib", "inner::tests::slow"]])
            self.assertEqual(test_path.scenarios("not_a_test", root), [])


if __name__ == "__main__":
    unittest.main()
