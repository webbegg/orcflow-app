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

# String and char literals, so braces inside them don't count. Raw strings
# with braces inside a #[cfg(test)] item are rare enough to be left out.
LITERAL = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\'')
CFG_TEST = re.compile(r"^\s*#\[cfg\(test\)\]")


def code_of(line, in_comment):
    """(the line's code without literals and comments, still in a block comment?)."""
    line = LITERAL.sub('""', line)
    out = []
    i = 0
    while i < len(line):
        if in_comment:
            end = line.find("*/", i)
            if end < 0:
                return "".join(out), True
            in_comment = False
            i = end + 2
        elif line.startswith("//", i):
            break
        elif line.startswith("/*", i):
            in_comment = True
            i += 2
        else:
            out.append(line[i])
            i += 1
    return "".join(out), in_comment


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

    The item ends at a `;` met before any `{` and outside brackets (so
    `[u8; 4]` in a signature doesn't end it), or at the `}` closing its first
    `{`. Further attributes in between belong to the same item.
    """
    depth = 0
    nesting = 0
    opened = False
    in_comment = False
    rest = lines[i][col:]
    while True:
        code, in_comment = code_of(rest, in_comment)
        for ch in code:
            if ch == "{":
                depth += 1
                opened = True
            elif ch == "}":
                depth -= 1
                if opened and depth == 0:
                    return i + 1
            elif ch in "([":
                nesting += 1
            elif ch in ")]":
                nesting -= 1
            elif ch == ";" and not opened and nesting <= 0:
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
