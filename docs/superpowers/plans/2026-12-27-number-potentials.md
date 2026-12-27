# Potential name and numbering per connection (number spec stages 5 and 6)

Spec: `docs/superpowers/specs/2026-12-25-potential-wire-number-design.md`. Screen 33.

## Decisions taken where the spec is silent
- Potential name of a net: the name of the label or net mark that carries the `potential` attribute (several:
  first in natural order); a potential followed through a contact, fuse or breaker keeps that name. No new field
  in `PotentialDef`.
- `PotentialName` on a net without a name: the element and the fixed text next to it are left out.
- Format 44: `NumberingRule.scope`, `through_terminal`, `Token::PotentialName`, reset per potential, and
  `ConnectionData.number`. Additive, default values are not written.
- `through_terminal` acts on scope Net only. With `Connection` every conductor is its own unit anyway.
- Scope Connection: a connection shows its own number (connection data), else the number of its wires (so saving
  the rule changes nothing on the drawing). The wires of a net carry a number only while every connection of the
  net has that same one; otherwise the numbers are drawn from the connection table.

## Steps
1. Tests for unchanged per-net results (rule defaults) and format 43 -> 44.
2. Rule types and migration step.
3. Potential name (`potential.rs`), token, reset per potential.
4. `through_terminal: Change`: split numbering units at strip terminals.
5. `connection_number.rs`: numbers per connection (run, set, outputs, labels, checks).
6. Canvas, format dialog keeps the new fields, locales.
7. CLI `wire-numbering`, MCP description, docs, manual, test cases, spec as-built.

UI: screen 33 does not show 「接続ごと」 and hides 「電位ごと」 until potentials can be entered in the interface; the
scope and terminal settings have no control (feature inventory section 11).
