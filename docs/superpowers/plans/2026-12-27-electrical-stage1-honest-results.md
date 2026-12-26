# Electrical model, stage 1 "Honest results": remainder

Spec: `docs/superpowers/specs/2026-12-25-electrical-model-design.md`. No file format change.

## Already built before this plan

`parse_quantity` with units, the solve status (solved / failed / not run with a cause), missing solver nodes
rejected instead of read as 0 V, wire sizes outside the table reported as not judged, a warning for unreadable
ratings.

## Remainder

1. `parse_quantity`: prefixes `p`, `n`, `G`.
2. One accessor on `DeckOptions` for every rating and value (`number`, `fuse_rating`, `source_volts`,
   `converter_volts`). An unreadable or negative value is never replaced by another value or a default.
3. `elec.unreadable_value` / `sim.unreadable_value` (error) replace `*.rating_unreadable`. A value the circuit
   calculation needs (source and converter values) stops the calculation; the approximation still judges what
   does not need it, and a voltage drop without a supply voltage is `elec.not_judged`. An ambiguous load current
   in the value field is unreadable too.
4. `SolveStatus::Failed` carries its cause (`deck` or `solver`); a missing solver stays `not_run` / `no_solver`.
5. The ampacity table is named in the calculation assumptions. Its values do not change.

Not done here: a `partial` status (an incomplete solver answer is discarded as a whole and reported as failed),
typed fields, table selection (stage 2), the result table of design 06.
