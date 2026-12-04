"""Tests for scripts/code-shape.py. Python 3.9, standard library only."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "code-shape.py"


def code(n):
    """n counted lines of Rust."""
    return "".join("let x%d = %d;\n" % (i, i) for i in range(n))


class CodeShape(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "crates" / "a" / "src").mkdir(parents=True)

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, rel, text):
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def run_shape(self):
        return subprocess.run(
            [sys.executable, str(SCRIPT), str(self.root)],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            universal_newlines=True,
        )

    def test_small_files_pass_quietly(self):
        self.put("crates/a/src/lib.rs", code(800))
        r = self.run_shape()
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertNotIn("warning", r.stdout)

    def test_over_800_warns(self):
        self.put("crates/a/src/lib.rs", code(801))
        r = self.run_shape()
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertIn("warning: crates/a/src/lib.rs: 801 lines", r.stdout)

    def test_over_1500_fails_with_13(self):
        self.put("apps/b/src/main.rs", code(1501))
        r = self.run_shape()
        self.assertEqual(r.returncode, 13, r.stdout)
        self.assertIn("error: apps/b/src/main.rs: 1501 lines", r.stdout)

    def test_blank_and_comment_lines_dont_count(self):
        text = code(1400) + "\n" * 200 + "    // a comment\n" * 200 + "/// doc\n" * 50
        self.put("crates/a/src/lib.rs", text)
        r = self.run_shape()
        self.assertEqual(r.returncode, 0, r.stdout)

    def test_test_files_warn_over_1000_and_never_fail(self):
        self.put("crates/a/src/launch_tests.rs", code(1600))
        self.put("crates/a/src/plugins/tests.rs", code(1001))
        self.put("crates/a/tests/settings.rs", code(1600))
        r = self.run_shape()
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertIn("warning: crates/a/src/launch_tests.rs: 1600 lines", r.stdout)
        self.assertIn("warning: crates/a/src/plugins/tests.rs: 1001 lines", r.stdout)
        self.assertIn("warning: crates/a/tests/settings.rs: 1600 lines", r.stdout)
        self.assertNotIn("error", r.stdout)

    def test_inline_cfg_test_module_doesnt_count(self):
        text = (
            code(700)
            + "#[cfg(test)]\nmod tests {\n    use super::*;\n"
            + "    fn s() -> &'static str { \"}\" }\n"
            + "    fn c() -> char { '{' }\n"
            + code(900)
            + "}\n"
        )
        self.put("crates/a/src/lib.rs", text)
        r = self.run_shape()
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertNotIn("warning", r.stdout)

    def test_cfg_test_on_a_semicolon_item_removes_only_that_item(self):
        self.put("crates/a/src/lib.rs", "#[cfg(test)]\nmod t;\n" + code(1501))
        r = self.run_shape()
        self.assertEqual(r.returncode, 13, r.stdout)
        self.assertIn("1501 lines", r.stdout)

    def test_cfg_test_on_one_line_item(self):
        self.put("crates/a/src/lib.rs", "#[cfg(test)] mod t;\n" + code(1501))
        r = self.run_shape()
        self.assertEqual(r.returncode, 13, r.stdout)
        self.assertIn("1501 lines", r.stdout)

    def test_cfg_test_fn_with_an_array_type_skips_its_body(self):
        text = (
            code(700)
            + "#[cfg(test)]\nfn fixture() -> [u8; 4] {\n"
            + "    /* { */\n"
            + code(900)
            + "}\n"
        )
        self.put("crates/a/src/lib.rs", text)
        r = self.run_shape()
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertNotIn("warning", r.stdout)

    def test_target_folders_are_skipped(self):
        self.put("crates/a/target/debug/build/gen.rs", code(2000))
        r = self.run_shape()
        self.assertEqual(r.returncode, 0, r.stdout)


if __name__ == "__main__":
    unittest.main()
