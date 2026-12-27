# Project-wide DC and contact states (electrical model stage 3)

Spec: `../specs/2026-12-25-electrical-model-design.md`, Staged rollout 3.

## Already in place (verify, do not rebuild)

- The solver runs on a snapshot outside the document lock and the result carries the revision (engine stage 6,
  `madake-mcp/src/derived.rs`).
- Verification solves the whole project on one merged sheet and judges the accumulated drop per load.
- Coils operate contacts by iteration (`sim.rs::settle_contacts`); study cases hold open and operated lists.

## Work

1. `project_sim.rs`: build the deck once from all schematic sheets (merged sheet, moved out of `verify.rs`);
   a sheet id only filters the result. A variant sheet is still solved alone.
2. Sources in project order; per-system supply voltage for coils and for the view; second isolated battery
   tied to ground; an AC supply on another sheet does not stop the DC calculation.
3. A sheet with no path to any source is an error, never 0 V.
4. Coil drop-out: field `dropout_ratio` (spec default 10 %), hysteresis in the iteration, shown in the
   properties panel as drawn in screen 34.
5. Entry points: omit `sheet_id` = whole project (IPC, Link API, MCP, CLI). Study case conditions apply to all
   solved sheets.
6. No file format change: `open_switches` / `operated` stay as they are (same meaning as `ForcedOpen` /
   `Operated`). Manual, test cases, CLI and API documents.

## Tests (write first)

Project deck through a label, two isolated systems, coil on one sheet and contact on another, unstable pair,
drop-out holding, view filtering, sheet without a path to a source, AC supply elsewhere, drop accumulated over
three sheets.
