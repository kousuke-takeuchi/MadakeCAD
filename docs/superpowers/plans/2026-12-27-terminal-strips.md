# Terminal strips as devices (connection model, stage 3)

Spec: `docs/superpowers/specs/2026-12-25-connection-model-design.md`, sections 4, Commands, Effects, Staged rollout.

## Approach

- The strip device holds the content (`Device.content`, new module `madake-base/src/strip.rs`):
  terminal numbers by key, jumpers, accessories, sides.
- A symbol carries a view of its part of the content as attributes (the same pattern as `reference`, a copy
  of the device tag). Sheet-only readers, copy and paste, templates, macros and importers keep working.
  The view is not written to the file.
- After each edit the engine takes attributes that the edit changed into the content, then rewrites the views.
  Undo restores the content with the `SetStrip*` commands.
- A symbol places the poles named by `strip_poles` (default 1..n). Two symbols with one reference share a
  strip only when their poles do not overlap.

## Tasks (test first)

1. `strip.rs`: content types, keys, view, absorb, settle. Migration step 40 with fixture
   `fixtures/before-terminal-strips.mdkproj`; charts, wire list and netlist equal before and after.
2. Commands `SetStripTerminals`, `SetStripJumpers`, `SetStripAccessories`, `SetStripSides`.
3. Jumpers between any two terminals; netlist and connection table across symbols and sheets;
   `strip.jumper_unknown_terminal`.
4. Strips over several symbols: share rule, duplicate check, one chart and report, renumber / levels / spare.
5. Explicit sides.
6. Frontend: jumper rule and multi-symbol editing in the terminal editor. Manual, test cases, docs.
