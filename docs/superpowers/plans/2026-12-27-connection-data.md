# Connection data (connection model stage 4)

Spec: `../specs/2026-12-25-connection-model-design.md`. Screen: `design/opendesign/screens/35-connections.html`.

## Decisions
- The key of stored data is the pair of drawn terminals: symbol entity id, raw pin name, symbol-local side, port contact.
  Entity ids survive moving, rerouting, wire splits, terminal renumbering, device renaming, undo and redo.
  Sheet duplication copies the data to the new ids; copy and paste carries it inside the macro commands.
- Data whose pair is no longer a connection stays in the file, is reported, is never applied to another pair,
  and is removed only by `prune_connection_data`.
- Length of a connection = entered length, else the current rule (the one whole drawn wire, or the cable).
  Entering a length on a connection that is one whole wire also writes `Wire.length_m`; editing that wire length
  updates the entry. Calculations and the BOM read `connection_data::with_connection_lengths`.
- Capacity: part columns `terminal_max_wires` / `terminal_max_sq`, copied to the symbol attributes on placement.
  No data means no judgement.
- File format 41 (additive). `CONNECTION_DATA_FORMAT` is the only place with the number.

## Steps
1. Tests `crates/madake-base/tests/connection_data.rs` (red), with fixture of format 40.
2. `connection_data.rs`: types, commands (`set_connection_data`, `set_connection_lengths`,
   `prune_connection_data`, `set_termination_rules`), lookup, listing, diagnostics.
3. Engine wiring: patch ops, migration, sheet duplicate, macros, wire length sync.
4. Reports: wire list columns for end treatments (only when there are any), BOM wire rollup.
5. Parts database columns; Link API `GET /connections`, MCP tools, CLI `connections`.
6. FreeCAD add-on: route stubs and length write-back per connection (old add-on keeps working).
7. UI: connection dialog, property panel section, orphan removal dialog, context menu.
8. Manual page, test cases, docs, spec "as built", specification generation, checks.
