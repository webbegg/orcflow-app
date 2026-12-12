# Flow: export-csv

Status: routing
Request: "Let users export the report table as CSV, with the filters they set | kept."

## Route

| # | Phase | Decision | Reason | State | Pointer |
| --- | --- | --- | --- | --- | --- |
| 0 | Setup | skip | the tracker is local files | skipped | |
| 1 | Intake | skip | our own idea | skipped | |
| 2 | Diagnose | skip | nothing is broken | skipped | |
| 3 | Map | skip | well scoped | skipped | |
| 4 | Research | run | CSV quoting rules (RFC 4180) | done | .scratch/export-csv/research.md |
| 5 | Grill | run | "export" is a new domain term | pending | |
| 6 | Prototype | skip | no open UI question | skipped | |
| 7 | Spec | run | always | pending | |
| 8 | Tickets | run | always | pending | |
| 9 | Build | run | always | pending | |
| 10 | PR | skip | the tracker is local files | skipped | |
| 11 | Retro | run | always | pending | |

## Log

- L1 (request): "Let users export the report table as CSV, with the filters they set | kept."
