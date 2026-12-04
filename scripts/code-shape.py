#!/usr/bin/env python3
"""File-size ratchet for Rust sources.

    scripts/code-shape.py [root]

Counts each `.rs` file under `crates/` and `apps/`, leaving out inline
`#[cfg(test)]` items, blank lines and `//` comment-only lines.

  source files: warn over 800 lines, fail over 1,500 (exit 13)
  test files (`*_tests.rs`, `tests.rs`, anything under a `tests/` folder):
                warn over 1,000, never fail

Python 3.9, standard library only.
"""

import re
import sys
from pathlib import Path

SOURCE_WARN = 800
SOURCE_FAIL = 1500
TEST_WARN = 1000
FAIL_EXIT = 13

SKIP_DIRS = {"target", ".git", "node_modules"}

# String and char literals, so braces inside them don't count.
LITERAL = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\'')
CFG_TEST = re.compile(r"^\s*#\[cfg\(test\)\]")


def code_of(line):
    """The line without literals and trailing `//` comments, for brace counting."""
    line = LITERAL.sub('""', line)
    cut = line.find("//")
    return line if cut < 0 else line[:cut]


def counted_lines(text):
    lines = text.splitlines()
    count = 0
    i = 0
    while i < len(lines):
        line = lines[i]
        match = CFG_TEST.match(line)
        if match:
            i = skip_item(lines, i, match.end())
            continue
        stripped = line.strip()
        if stripped and not stripped.startswith("//"):
            count += 1
        i += 1
    return count


def skip_item(lines, i, col):
    """Index of the first line after the item the attribute on line i applies to.

    The item ends at a `;` met before any `{`, or at the `}` closing its first
    `{`. Further attributes in between belong to the same item.
    """
    depth = 0
    opened = False
    rest = lines[i][col:]
    while True:
        for ch in code_of(rest):
            if ch == "{":
                depth += 1
                opened = True
            elif ch == "}":
                depth -= 1
                if opened and depth == 0:
                    return i + 1
            elif ch == ";" and not opened:
                return i + 1
        i += 1
        if i >= len(lines):
            return i
        rest = lines[i]


def is_test_file(rel):
    name = rel.name
    return name == "tests.rs" or name.endswith("_tests.rs") or "tests" in rel.parts[:-1]


def rust_files(root):
    for top in ("crates", "apps"):
        base = root / top
        if not base.is_dir():
            continue
        for path in sorted(base.rglob("*.rs")):
            rel = path.relative_to(root)
            if SKIP_DIRS.intersection(rel.parts[:-1]):
                continue
            yield path, rel


def main(argv):
    root = Path(argv[1]) if len(argv) > 1 else Path(__file__).resolve().parent.parent
    failed = False
    for path, rel in rust_files(root):
        n = counted_lines(path.read_text(encoding="utf-8", errors="replace"))
        if is_test_file(rel):
            if n > TEST_WARN:
                print("warning: %s: %d lines (test files: warn over %d)" % (rel.as_posix(), n, TEST_WARN))
        elif n > SOURCE_FAIL:
            print("error: %s: %d lines (limit %d; split the file)" % (rel.as_posix(), n, SOURCE_FAIL))
            failed = True
        elif n > SOURCE_WARN:
            print("warning: %s: %d lines (warn over %d)" % (rel.as_posix(), n, SOURCE_WARN))
    return FAIL_EXIT if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
