# Export the report table as CSV

## Problem

People copy the report table into a spreadsheet by hand, row by row, and lose the filters they set on the way.

## Solution

The report page gets an **Export CSV** button. The file holds the rows the table shows, with the user's filters kept, and names the filters in its first line.

## User stories

1. As an analyst, I export the filtered report, so that my spreadsheet holds only the rows I care about.
2. As an analyst, I export a large report without the page freezing.

## Decisions

- CSV follows RFC 4180: a cell holding a comma, a quote or a line break is quoted, its quotes doubled.
- The file is named `<report>-<yyyy-mm-dd>.csv`.
- Reports of more than 10,000 rows export in the background.

## Out of scope

- Excel files.
- Scheduled exports.
