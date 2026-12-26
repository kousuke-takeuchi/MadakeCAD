# Approved Screens 27 to 31 Implementation Plan

**Goal:** Implement the five screen designs the user approved on 2026-12-27 (`design/opendesign/screens/27` to `31`) and four small open items.

**Spec:** the design HTML files including their explanatory notes. They are the authority: wording, states and order are implemented as drawn. This plan only records what the drawings leave open.

## Global constraints

- Read `CLAUDE.md` first. Every document edit is one `Command` through `Engine::execute()`; one save is one undo step.
- Every feature commit carries its manual page (`manual/`, Japanese only), its manual test case (`tests/manual_cases/TC-<AREA>-<NNN>.md`, next free number), and the inventory (`docs/internal/feature-inventory.md`, `docs/internal/design-system.md`). `.md` files in `docs/` that have a `.ja.md` pair are changed in both.
- Tests: Rust has two `///` lines (English, then Japanese) directly before `#[test]`; Vitest has a `// ja:` line directly before `it(`. Then run `python3 scripts/gen_spec.py`. Never hand-edit `docs/13-specification*`. Never delete, skip or weaken a test. Write the failing test first.
- UI strings go in all six `src/locales/*.json`; `src/i18n/i18n.test.ts` enforces the wording rules. Dialog footers put the action before Cancel (`dialogFooter.test.ts`). Colours only through the CSS variables of `src/App.vue`.
- Japanese: です・ます, short sentences, no em dashes, no developer words. A Japanese UI string that is drawn in the design is used verbatim (write `Cmd+Z`, not a symbol).
- Commit messages are in English, conventional prefix, no `Co-Authored-By` or any other AI trailer. One commit per item. No push, no stash, no reset.
- Never open or quote anything under `docs/references/`. Sample data uses invented names (`SAMPLE0001`, `RLY-24V`).
- Do not start the app or any server on 1420 / 9310.
- Rust: `export PATH="$HOME/.cargo/bin:$PATH" CARGO_BUILD_JOBS=4`, focused tests only (`cargo test -p <crate> <filter>`). Frontend: `npx vitest run <files>` and `npx vue-tsc --noEmit`.
- Browser mode (Link API) and Tauri IPC both have to work: `src/ipc.ts` and `src/stores/chat.ts` have one implementation of each. A new Link API route is documented in `docs/10-automation-api.md` and `.ja.md`.

## Task 1: small items (four commits)

1. `SimulationPanel.vue` next to a second bottom panel (`.bottom-panels` in `EditorLayout.vue`): the body with the rating findings keeps a usable minimum height (at least about three rows). The stack scrolls when the sum does not fit in 45 %.
2. Terminal editor: `TerminalRow` in `terminal_chart.rs` keeps the stored colour keys. The Japanese colour name is applied only where the CSV, the sheet and the diagram are printed (follow `panel_wiring.rs`); printed output stays byte-identical. The dialog localizes the colour through the i18n catalog. Update the `/terminals/chart` sentence in `docs/10-automation-api*.md`.
3. PLC table: CSV import asks with the existing discard confirmation when there is unsaved input.
4. Manual pages that still describe the unsaved-changes prompt as ［Yes］: `manual/how-to/import/dxf.md`, `manual/how-to/import/kicad.md`, `manual/how-to/settings/update.md`, `tests/manual_cases/TC-IMPORT-004.md`, `TC-IMPORT-007.md`. Check the labels against `src/locales/ja.json` and which dialog each path really opens in the code.

## Task 2: message list (`27-log-list.html`)

- `ui.log(line, severity = "info")` records `{ id, time, severity, text }`, capped at 200. Go through every caller and pass `error` / `warning` where the text reports a failure or a warning.
- Tool guidance ("click to add a point") stays in the status bar and is not a message: it goes through a separate action and does not enter the list. The list is for results.
- A toast adds one row (title and body as one text; `ok` becomes `info`). Where a caller both logs and shows a toast for the same event, only one row may appear.
- An `err` toast gets the action "メッセージを表示" as long as it has fewer than two other actions.
- The unread count is the number of errors since the list was last opened; while the list is open, new errors do not count.
- Switching the project keeps the messages. Clearing empties the list and the status bar text.
- Pure logic (filter, counts, tab-separated copy text, cap) lives in a store with tests.

## Task 3: delete conversations (`30-chat-delete.html`)

- `AgentManager` deletes one or all conversations; a conversation that is answering is refused (one) or kept (all).
- The history file beside the saved project is updated first: read it, drop the deleted ids, write it atomically. Conversations that were never saved are not written by a delete. When the write fails, nothing is removed from memory and the error toast appears. A project that was never saved only changes memory.
- After a delete, saving the project must not bring a deleted conversation back, also when no conversation is left (`save_chat_beside` returns early on an empty list: check it).
- Right click menu, keyboard selection, focus on Cancel, Esc, and the next conversation after deleting the shown one: as drawn.

## Task 4: wire part table (`28-wire-part-table.html`)

- The dialog edits a draft and sends `set_wire_parts` once. An unchanged draft sends nothing.
- Parsing a CSV without applying it, and writing a CSV from the draft, use the existing `parse_wire_parts_csv` / `wire_parts_csv` rules in Rust through new IPC and Link API entries (no second parser in TypeScript).
- Duplicate and "used in drawing" use the same key as the lookup (`wireParts.ts`): colour names in English and Japanese are the same, spaces and letter case are ignored.
- The colour list is the list the properties panel uses. A stored or imported colour that is not in it is kept and shown as an extra option of that row, so nothing is lost.
- Cancel, Esc and the outside click with unsaved changes follow the drawing ("キャンセル" discards).

## Task 5: 3D model of a part (`29-part-3d-model.html`)

- New IPC: read one part by its part number, set only `model_3d` of an existing part (never write the whole part back), and check whether a file exists. The part number match is the one the parts database uses.
- The row shows for a symbol and for a footprint, for a single selection with a part number. It reloads after a save.
- Accepted extensions are those of the FreeCAD add-on (`model_kind` in `freecad-addon/madakecad_link/linking.py`), letter case ignored. The path must be absolute.
- In browser mode the file picker and the existence check work as far as the Link API allows; do not add a Link API route that lets a web page probe arbitrary paths.

## Task 6: scale of a panel layout sheet (`31-panel-scale.html`)

One principle: **sheet coordinates stay real millimetres; the paper is a window that is S times larger.** S is the denominator (1, 2, 5, 10, 20). Everything the drawing calls "on paper" (text height, balloons, dimension ends, gaps and ticks, line width, frame, title block, the parts legend and the wire legend) is multiplied by S in sheet coordinates. Stored coordinates and sizes never change with the scale. S = 1 is byte-identical to the current output (golden files unchanged).

- Model: a field on `Sheet` with serde default 1, not written when 1. `format_version` takes the next free number (an older build would draw the sheet wrongly), with a migration test. Accessors on `Sheet`: the factor (always 1 for a schematic sheet) and the paper size in sheet coordinates.
- Command: `SetSheetPaper` gets an optional scale (absent = keep). Size, orientation and scale are one command and one undo step. A value outside the list, or a scale on a schematic sheet, is an error. The patch, the TypeScript mirror and the MCP description of commands follow. Duplicating a sheet keeps the scale.
- Real size (not multiplied): outline, mounting plate inset, rail height, ducts, footprints, nameplates **including their engraved text** (the text belongs to the real plate and has to fit in it), the gap of a nameplate, distances and values of dimensions, coordinates, grid, snap to rails.
- On paper (multiplied by S): reference and part number text of a footprint, outline name, free text height, shape line widths, balloons with leader, dimension text, ticks, gaps, hatch pitch of ducts, both legends.
- SVG (and so PDF, raster, preview): the page keeps the paper size in mm; panel content goes into one `<g transform="scale(1/S)">`, frame and title block stay outside.
- DXF: model space keeps real size, the frame and title block are written S times larger, extents follow (the AutoCAD convention: draw full size, enlarge the border).
- Hit tests, bounding boxes (`transform.rs`, `leader.rs`, `controller.ts`), zones (`xref.rs`, search, status), `erc.outside_paper`, zoom to fit and the smallest zoom use the same factor. The zoom percentage in the status bar is relative to the paper.
- Title block: `{title_block.scale}` / `{scale}` prints `1:S` for a panel sheet and the stored text for a schematic sheet; Rust and TypeScript agree. The field cannot be edited by hand for a panel sheet (show it read-only where the title block is edited).
- "Fits": the outline's width and height compared with the inner frame of the sheet's frame template times S. The suggestion is the smallest S that fits. When no S fits, the warning says so and offers no button.
- The status bar button, its list and the toast button send the same command as the dialog. After a scale change of the visible sheet the view fits the paper again.
- The toast appears once after drawing an outline with the outline tool.
