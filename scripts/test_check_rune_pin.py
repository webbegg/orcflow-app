"""Tests for scripts/check-rune-pin.py. Python 3.9, standard library only."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "check-rune-pin.py"

REV = "3845da27466cc649437e1543cb51b8ec115df99c"
OTHER = "9d4b46361111111111111111111111111111aaaa"
URL = "https://github.com/anomalyco/rune"

TOML = """[workspace]
members = ["crates/*"]

[workspace.dependencies]
rune = {{ git = "{url}", rev = "{dep}" }}
rune-kit = {{ git = "{url}", rev = "{dep}", features = ["x"] }}
serde = "1"

[patch.crates-io]
winit = {{ git = "{url}", rev = "{patch}" }}
"""

LOCK = """[[package]]
name = "rune"
version = "0.1.0"
source = "git+{url}?rev={rev}#{commit}"

[[package]]
name = "psychoscript"
version = "0.1.0"
source = "git+https://github.com/anomalyco/psychoscript?rev={other}#{other}"

[[package]]
name = "winit"
version = "0.30.0"
source = "git+{url}?rev={rev}#{winit}"
"""


class RunePin(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, dep=REV, patch=REV, commit=REV, winit=REV):
        (self.root / "Cargo.toml").write_text(TOML.format(url=URL, dep=dep, patch=patch))
        (self.root / "Cargo.lock").write_text(
            LOCK.format(url=URL, rev=dep, commit=commit, winit=winit, other=OTHER)
        )

    def run_pin(self):
        return subprocess.run(
            [sys.executable, str(SCRIPT), str(self.root)],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            universal_newlines=True,
        )

    def test_all_equal_passes(self):
        self.write()
        r = self.run_pin()
        self.assertEqual(r.returncode, 0, r.stdout)

    def test_short_rev_matching_the_lock_commit_passes(self):
        self.write(dep=REV[:12], patch=REV[:12])
        r = self.run_pin()
        self.assertEqual(r.returncode, 0, r.stdout)

    def test_a_patch_on_another_rev_fails_naming_it(self):
        self.write(patch=OTHER)
        r = self.run_pin()
        self.assertEqual(r.returncode, 14, r.stdout)
        self.assertIn("winit", r.stdout)
        self.assertIn(OTHER, r.stdout)

    def test_a_lock_entry_on_another_commit_fails_naming_it(self):
        self.write(winit=OTHER)
        r = self.run_pin()
        self.assertEqual(r.returncode, 14, r.stdout)
        self.assertIn("Cargo.lock", r.stdout)
        self.assertIn("winit", r.stdout)

    def test_no_rune_dependency_fails(self):
        (self.root / "Cargo.toml").write_text('[workspace]\nmembers = []\n')
        (self.root / "Cargo.lock").write_text("")
        r = self.run_pin()
        self.assertEqual(r.returncode, 14, r.stdout)


if __name__ == "__main__":
    unittest.main()
