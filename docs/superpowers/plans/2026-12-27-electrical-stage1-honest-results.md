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

6. Reading the value field of a supply or converter: one voltage is used as it is; of several voltages the only
   one marked DC is used when all the others are marked AC (`AC100-240V/DC24V`). A converter does not take an AC
   voltage as its output. A breaker rating is the value in `AT`, never the frame (`AF`).
7. An empty converter value and an efficiency outside 0 to 1 are unreadable values. An empty source is still
   24 V and an empty efficiency 90 %; both are named in the assumptions (the default becomes a project setting
   in stage 2). A fuse without a rating is `elec.not_judged` / `sim.not_judged`.
8. In the verification an unreadable supply or converter is left out of the deck and the rest is solved. What is
   connected to it (through contacts, and loads that carry no current) is also judged by the approximation, and
   the heavier finding is kept, because a shared 0 V wire carries current the solution does not contain. The
   status stays `failed` / `deck`, with a reason that names the parts. A simulation of a sheet with such a part
   is refused as a whole, because its result is drawn on the sheet; other sheets are not affected.

Not done here: a `partial` status (an incomplete solver answer is discarded as a whole and reported as failed),
typed fields, table selection (stage 2), the result table of design 06.
