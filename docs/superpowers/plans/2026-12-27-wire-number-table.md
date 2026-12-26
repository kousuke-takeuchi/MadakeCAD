# Wire number table (stage 1) plan

Spec: `docs/superpowers/specs/2026-12-25-potential-wire-number-design.md`, stage 1.

## Design

- `Project.wire_numbers` is the truth; a wire points at one entry with `Wire.number`.
- `Wire.net` / `net_fixed` stay in memory and in the API as a copy of the entry, so existing clients keep
  working. The file does not hold them for wires that point at an entry.
- `number_table.rs` owns all writes. `Engine` runs one reconcile pass after each edit that adopts text written
  by older paths and removes numbers no wire points at. The inverse restores the table.
- Readers call `number_table::shown` / `shown_sheet`; the canvas asks for `number_labels`.

## Steps

1. Types (`wire_number.rs`), format 35, migration step.
2. `SetWireNumber`, legacy `SetWireNumbers` on the net, reconcile, history.
3. Netlist winner by state and issue order; diagnostics `wireno.*`.
4. Reports, DXF import, canvas query, properties panel.
5. Locales, manual, test cases, internal docs.

## Left for later stages

`SetWireNumberState`, mode `ExceptManual`, state interface (stage 2); one number across sheets (stage 3);
`wire_numbering` rules (stage 4); potentials (stage 5); cable core numbers.
