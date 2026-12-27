# Wire number screens and formats (stage 2 interface, stage 4)

Spec: `specs/2026-12-25-potential-wire-number-design.md` (decisions 8 to 11). Screen: `design/opendesign/screens/33-wire-numbers.html`.

## Decisions 8 to 11

- Supply or ground net (`supply_net.rs`): a net whose label or net-mark name is a supply or ground name. Names
  given by a net mark symbol (ground, PE, FG, power rail) always count. A label name counts when it is
  `PE FG E SG GND AGND DGND PGND VCC VDD VSS VEE L N L1 L2 L3`, a voltage (`24V`, `0V`, `+24V`, `DC24V`,
  `AC200V`), or `P`, `N`, `V` followed by two or more digits (`P24`). Case is ignored.
- Runs skip such a net completely, so typed and older numbers stay. Where it has no number, drawings and
  reports print the name (`printed_sheet`, `shown`), only on drawings that have at least one wire number, so
  unnumbered files look as before.
- Mode `All` replaces typed numbers that are not digits too. Fixed numbers stay.
- Motor starter: both rails and the battery feed become 2 sq.

## Stage 2 screen

- `WireNumberPanel.vue` (number, state, duplicate, two numbers, shared number, multi-selection, confirmation).
- Wire context menu and F2. Numbering dialog with the target "selected wires" and counts per state
  (`RenumberWires.wires`, query `wire_number_counts`). `WireNumberStateDialog.vue`.
- The state shown as 固定 becomes 確定 everywhere. Removing the mark gives 手動.

## Stage 4

- `numbering_rule.rs`: `NumberingRule { format, reset, start, step, exclude, unique_in, show }`, tokens
  `text`, `sheet{digits}`, `zone_row`, `zone_col`, `counter{digits}`. `scope`, `through_terminal` (stage 6) and
  `potential_name` (stage 5) are left out.
- `Project.wire_numbering`, command `set_wire_numbering`, patch op, file format step 39.
- `RenumberWires.start` becomes optional; without it the rule's start is used.
- `WireNumberFormatDialog.vue` with presets and a preview from the backend.

## Order

Test first for each step; commit decisions, screen, formats separately.
