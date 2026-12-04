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


def mentions_rune(line):
    """The Rune URL, not a longer repository name such as `rune-x`."""
    return re.search(re.escape(URL) + r'(?:\.git)?(?:["?#]|$)', line) is not None


def toml_revs(text, errors):
    """(name, rev or None) for each Rune git entry. Only one-line inline tables
    are understood; any other line naming the Rune URL is an error, so the check
    never passes over an entry it couldn't read."""
    found = []
    for n, line in enumerate(text.splitlines(), 1):
        entry = TOML_ENTRY.match(line)
        if entry:
            rev = TOML_REV.search(line)
            found.append((entry.group(1), rev.group(1) if rev else None))
        elif mentions_rune(line) and not line.lstrip().startswith("#"):
            errors.append(
                "Cargo.toml:%d: can't read this Rune entry; write it on one line as "
                '`name = { git = "%s", rev = "..." }`' % (n, URL)
            )
    return found


def lock_commits(text, errors):
    """(package name, commit) for each package locked from the Rune repository;
    a Rune source without a commit is an error."""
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
        elif line.startswith("source = ") and mentions_rune(line):
            errors.append("Cargo.lock: %s has a Rune source without a commit: %s" % (name, line))
    return found


def main(argv):
    root = Path(argv[1]) if len(argv) > 1 else Path(__file__).resolve().parent.parent
    errors = []
    toml = toml_revs((root / "Cargo.toml").read_text(encoding="utf-8"), errors)
    lock_path = root / "Cargo.lock"
    if lock_path.exists():
        lock = lock_commits(lock_path.read_text(encoding="utf-8"), errors)
    else:
        lock = []
        errors.append("Cargo.lock: missing")

    if not toml:
        errors.append("Cargo.toml: no dependency on %s" % URL)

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
