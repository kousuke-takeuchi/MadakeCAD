# Sheet operations, conversion notes and result grouping

Design: screens 03, 37 and the additions to screen 06 (approved 2026-12-27).

## Part 1: sheet operations

- Engine: `sheet_names::checked` trims a name and refuses an empty or used one for `RenameSheet` and for the
  name given to `DuplicateSheet`. Undo and redo write the old name as it was, so old files with empty or shared
  names stay editable. Renaming to the current name is not an edit.
- `stores/sheetOps.ts`: rename, move, drag target, duplicate (toast), delete (confirm). One command per action.
- Components: `SheetMenu`, `SheetNameInput`, `SheetDeleteDialog`; `composables/sheetDrag.ts` (pointer events,
  because the webview's drag and drop belongs to file drops). `ProjectPanel` and `FileTabs` use them.
- Left out: the "sheet properties" entry (no dialog yet) and the ribbon copies of the entries (inventory 11).

## Part 2: notes after opening an old file (screen 37)

- `Patch.notes` stays a list of texts (CLI, Link API, MCP unchanged). New optional `Patch.conversion` carries
  the kind of each note in the same order and the name of the copy of the old file the first save will keep.
- The migration steps mark each note as needing a check or as a change.
- UI: `ConversionDialog` once after opening; every note is also kept in the message list. With no note, a toast.

## Part 3: screen 06

Already on the branch (`resultTables.tableItems`, `unknownLoadCount`, `SimulationPanel`) with tests
(`resultTables.test.ts`, `resultPanels.test.ts`), manual text and TC-SIM-027. Nothing to build.

## Checks

`cargo test -p madake-base -p madake-mcp -p madake-cli`, `npx vitest run`, `npx vue-tsc --noEmit`,
`gen_spec.py --check`, `check_layers.py`, manual build.
