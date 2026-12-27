# Engine stages 7 to 9: history limit, rollback, crate cuts, per-sheet derived data

Spec: `docs/superpowers/specs/2026-12-25-engine-build-design.md`, sections 1, 2, 4, 8.
Branch: `feature/engine-history`. No file format change.

## State found in the code

- Rule C (`HistoryCorrupt`, older entries dropped, redo kept, one message in the UI) is done (stage 2).
- Stage A of the crates and the first Stage B cuts (model layer) are done.
- Stage 6 has per-revision results and a per-drawing memo (`derived.rs` in base and mcp).
- Open: rule D (history limit), the rollback benchmark, stages 8 and 9.

## Task 1: history limit (stage 7, rule D)

1. New module `madake-base/src/history.rs`: the undo stack, limited to `HISTORY_LIMIT` = 200
   entries (spec decision 3b). It remembers the origin of every dropped entry.
2. `Engine::undo_depth` counts dropped entries too. Agent turns store depth ranges; a depth that
   stops at 200 would make later turns look empty and earlier ranges name other entries.
3. `revert_range` refuses a range whose edits of that origin were dropped (`RevertConflict`,
   nothing changes) instead of reverting a part of a turn.
4. Tests first. Manual page and test case.

## Task 2: rollback benchmark (stage 7, section 2)

Extend the ignored timing test to a large multi-sheet drawing. Gate (decision 1): build the
inverse-based rollback only if the project copy is a visible share of the time of one edit.

## Task 3: repeated derived work (stage 9)

Measure net extraction, number query, reports and canvas data after one edit on a large
multi-sheet drawing. Build the per-sheet cache only if work for untouched sheets is repeated, is
felt, and the change stays contained.

## Task 4: build time (stage 8)

Time a one-line change in `madake-base` followed by a workspace test build (`cargo build
--timings`). Cut only if the cut is mechanical, keeps `scripts/check_layers.py` and gains clearly.

## Results

Numbers and decisions are recorded in the spec ("As built").
