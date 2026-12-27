# Electrical stage 4: other sources

Spec: `2026-12-25-electrical-model-design.md` (stage 4). Potentials: smallest part of
`2026-12-25-potential-wire-number-design.md` stage 5. AC calculation (stage 5) is not started.

## Decisions
- Roles of the bundled power symbols live in one function (`potential::source_terminals`), not in `SymbolDef.sim`:
  giving `battery` a `sim` role would move it from the battery path of the deck and change DC results.
- `power_rail` and labels carry a potential that a person enters. A rail is not a source in the deck.
- A potential is the attribute `potential` (JSON) on a net label or net mark. Older builds keep unknown
  attributes, so there is no file format step.
- Nothing is guessed from a net name.
- DC systems stay in one deck (stage 3, equivalent results). Exclusion works per circuit instead: an unreadable
  supply or an unfed converter removes the values of its own circuit only.

## Tasks (test first, commit each)
1. `symbol.rs`: bundled `ac3_source` (L1, L2, L3, N, PE), electrical role, alternating supply.
2. `potential.rs`: `PotentialDef`, source terminals, potential per project net, `potential.conflict`.
3. `Command::SetPotential`, verification, Link API, MCP, CLI.
4. `project_sim.rs`: AC supply on the shown sheet; unreadable supply isolated; unfed converter has no value;
   AC reaches through transformer and rectifier.
5. `sim.rs` / `verify.rs`: AC coils are not operated by DC; AC supplies are not reported as unreadable.
6. Manual page, test cases, specs "as built", feature inventory section 11, `gen_spec.py`.
7. Compare DC results of templates, demo project and fixtures with the base commit.
