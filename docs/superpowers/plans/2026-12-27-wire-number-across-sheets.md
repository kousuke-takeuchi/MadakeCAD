# Wire numbers across sheets (stage 3, engine part of stage 2)

Spec: `specs/2026-12-25-potential-wire-number-design.md`.

## Rules

- Numbering unit = project net (`join_sheets`, jumpers included). Comparison copies are numbered alone.
- A net named by a signal label is numbered like any other net. Only nets with a supply or ground name get no number
  (decision 8). An earlier version of this plan left labelled nets on one sheet without a number.
- A sheet run writes the whole net, and reserves texts of every sheet except the sheet's comparison siblings.
- Display borrowing: a jumper-less group with no number of its own takes the winner (state, issue order) of the
  groups joined by name on other sheets. Groups with a number never change because of another sheet.
- Split (mode new): an automatic number held by two nets stays with the net of the top wire; the other gets a new one.
  Typed and fixed numbers stay on both and verification reports them.
- Modes: `append` (= `new`), `except_manual`, `renumber` (= `all`). `renumber` keeps the meaning of `all`,
  because the spec's staged rollout says so and the existing screen button sends it.
- `set_wire_number_state { ids, state }`. No file format change.

## Tasks

1. `madake-core/tests/number_sheets.rs` (failing first).
2. `wire_no.rs` planner on project nets; `number_table.rs` borrowing, state command, reconcile over linked sheets;
   outputs through `printed_sheet`; verification over the same nets.
3. MCP, CLI (`wire-numbers`, `wire-number-state`), canvas query and labels.
4. Manual, test cases, docs, measurement (`derived_cost.rs`), demo comparison.
