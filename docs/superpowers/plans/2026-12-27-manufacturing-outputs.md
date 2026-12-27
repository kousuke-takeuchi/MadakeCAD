# Manufacturing outputs (connection model stage 7)

Spec: `../specs/2026-12-25-connection-model-design.md`, "Reports as views of the table" and stage 7.

## Constraints

- Every end, number, colour, size, length and termination comes from the connection table. No second end resolver.
- No new screen, no file format change. No invented standards values or cut allowances.

## Tasks (test first, one commit each)

1. Deterministic connection table rows. Jumpers follow the sheet UUID order today: order them by end.
   `connection_data::listing` (Link API, MCP, `madake connections`) keeps the table order; orphaned data is sorted by end.
2. `madake-base/src/manufacturing.rs`: `harness`, `mark_tubes`, `wire_cut`, each returning columns, data rows
   and notes (what is missing). `WireData.boundaries` holds the harness boundary names, without cable references.
3. Report kinds `harness`, `mark-tubes`, `wire-cut`: CSV, sheet PDF, PDF book (on request, not in the default
   set), CLI `export`, MCP, Link API, the report dialog and the PDF book dialog (unchecked by default).
4. Manual pages, manual test cases, docs 04/05 (EN and JA), feature inventory, spec "As built", spec sheet.
5. Verify; compare every existing report of the fixtures and the demo between base and branch.

## Rules of the three reports

- Rows are physical conductors: wire and core connections. Jumpers, stacked terminals and mated poles have none.
- Wire cut list: wire connections only. A cable core is not cut as a single wire.
- Harness table: connections with a harness boundary name, one row each, sorted by harness, From, To.
  Equal names are one harness. Others are counted in a note.
- Mark tube data: one row per end, quantity 1. No text direction column: the drawing holds no such data.
- A second wire or core directly between the same two terminals has its own rows.
- Blank length stays blank and is counted in a note; so are blank numbers and wires that make no connection.
