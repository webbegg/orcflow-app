# 01: Write the report table as CSV

**What to build:** The report table can be written as CSV (RFC 4180): a header row naming the visible columns, then one line per row, with any cell holding a comma, a quote or a line break quoted.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] A cell with a comma, a quote or a line break is quoted, its quotes doubled
- [x] The header row names the visible columns, in their order
