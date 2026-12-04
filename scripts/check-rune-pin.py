#!/usr/bin/env python3
"""Every Rune dependency on one rev.

    scripts/check-rune-pin.py [root]

Fails (exit 14, naming each offender) unless every
`git = "https://github.com/anomalyco/rune"` entry in the root `Cargo.toml`
(dependencies and `[patch.crates-io]`) uses one `rev`, and every `Cargo.lock`
package from that repository is locked to a commit beginning with it.
Bump procedure: docs/rune-pin.md.

Python 3.9, standard library only (both files are parsed by lines).
"""

import re
import sys
from pathlib import Path

FAIL_EXIT = 14
URL = "https://github.com/anomalyco/rune"

TOML_ENTRY = re.compile(
    r'^\s*([A-Za-z0-9_.-]+)\s*=\s*\{.*\bgit\s*=\s*"' + re.escape(URL) + r'(?:\.git)?"'
)
TOML_REV = re.compile(r'\brev\s*=\s*"([^"]*)"')
LOCK_NAME = re.compile(r'^name = "([^"]+)"')
LOCK_SOURCE = re.compile(r'^source = "git\+' + re.escape(URL) + r'(?:\.git)?[?#][^"]*#([0-9a-f]+)"')


def toml_revs(text):
    """(name, rev or None) for each Rune git entry."""
    found = []
    for line in text.splitlines():
        entry = TOML_ENTRY.match(line)
        if entry:
            rev = TOML_REV.search(line)
            found.append((entry.group(1), rev.group(1) if rev else None))
    return found


def lock_commits(text):
    """(package name, commit) for each package locked from the Rune repository."""
    found = []
    name = None
    for line in text.splitlines():
        m = LOCK_NAME.match(line)
        if m:
            name = m.group(1)
            continue
        m = LOCK_SOURCE.match(line)
        if m:
            found.append((name, m.group(1)))
    return found


def main(argv):
    root = Path(argv[1]) if len(argv) > 1 else Path(__file__).resolve().parent.parent
    toml = toml_revs((root / "Cargo.toml").read_text(encoding="utf-8"))
    lock_path = root / "Cargo.lock"
    lock = lock_commits(lock_path.read_text(encoding="utf-8")) if lock_path.exists() else []

    if not toml:
        print("error: Cargo.toml: no dependency on %s" % URL)
        return FAIL_EXIT

    errors = []
    for name, rev in toml:
        if rev is None:
            errors.append("Cargo.toml: %s has no rev" % name)

    revs = [rev for _, rev in toml if rev]
    counts = {}
    for rev in revs:
        counts[rev] = counts.get(rev, 0) + 1
    pin = max(counts, key=lambda r: counts[r]) if counts else None
    if len(counts) > 1:
        for name, rev in toml:
            if rev and rev != pin:
                errors.append("Cargo.toml: %s is on rev %s, the rest on %s" % (name, rev, pin))

    if pin:
        for name, commit in lock:
            if not commit.startswith(pin):
                errors.append("Cargo.lock: %s is locked to %s, not rev %s" % (name, commit, pin))

    for error in errors:
        print("error: " + error)
    if errors:
        print("Every Rune entry must use one rev; see docs/rune-pin.md.")
        return FAIL_EXIT
    print("rune pin: %d entries on %s, %d locked packages agree" % (len(toml), pin, len(lock)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
