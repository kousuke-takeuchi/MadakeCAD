# Engine and build structure design (R5)

Date: 2026-12-25
Status: approved on 2026-12-27, implementation in progress by stage (see `2026-12-25-redesign-order.md`).
Scope: the `Engine` (history, rollback, patches, derived data), the file layer (migration, dirty state, autosave, recovery), and the crate layout of `madake-core` with its effect on build and test time.

Path shorthand: `core/` = `src-tauri/crates/madake-core/src/`, `mcp/` = `src-tauri/crates/madake-mcp/src/`, `tauri/` = `src-tauri/src/`. Line numbers are as of commit `73ceb2e`. `[Sn]` refers to the list in "Sources". Review ids (D1, D13, R5) refer to the full review of 2026-12-25 (`.superpowers/review/2026-12-25-full-review.md`, not in git).

## Problem

### Engine

1. Undo can get stuck (review D13). When applying the inverse of the top history entry fails, the entry is pushed back (`core/command.rs:565-584`), so every later undo meets the same entry and fails again. The existing test `a_failed_undo_keeps_the_edit_in_the_history` (`core/command.rs:3420-3458`) shows the trigger: one edit deletes the target of a note's leader, a second edit deletes the note; undoing the second edit re-adds the note through `AddEntity`, whose validation (`core/command.rs:858-863`) rejects it because the target is gone.
2. Redo is not deterministic (review D13). `AddSheet` builds the sheet inside `apply` (`core/command.rs:660-671`) and `Sheet::new_kind` draws a fresh id each time (`core/model.rs:432`). `redo` re-applies the stored forward commands (`core/command.rs:591`), so a redone `AddSheet` creates a sheet with a different id and later redo entries that name the first id fail. Only `AddSheet` has been checked; other commands that generate ids inside `apply` have not been audited.
3. Every batch, undo and redo copies the whole project. `apply_all` starts with `let snapshot = self.project.clone();` and restores it on failure (`core/command.rs:615-633`). The cost grows with the project, not with the edit. No measurement of this cost exists in this repository or in the shared notes of the sibling sessions as of this draft, so this document treats it as a suspected cost, not a measured one.
4. History has no limit. `undo_stack` and `redo_stack` are plain vectors (`core/command.rs:386-392`), and entries can hold whole sheets (`RestoreSheet`, `core/command.rs:680-683`).
5. A slow patch consumer loses edits silently. Patches go through a broadcast channel of capacity 256 (`mcp/lib.rs:63`, send at `mcp/lib.rs:92-96`). The webview forwarder continues after a lag error without a resync (`tauri/lib.rs:1005-1018`).
6. Nothing derived from the document is cached. The netlist is extracted twice per sheet verification (`core/verify.rs:385`, `:695`), again for the simulation deck (`core/spice.rs:634`) and again in `core/sim.rs:251`. The device, connection and wire-number specs of this set all add project-wide derived tables, which makes this cost matter more.
7. Long calculations hold the engine lock. The solver runs while the lock is held (`mcp/lib.rs:2260`, `mcp/link_api.rs:699`, `tauri/lib.rs:423`), so edits and reads wait.

### File layer

8. There is no migration chain. `migrate` only raises the version number (`core/io.rs:161-170`), and it runs on the typed `Project` after `serde_json::from_str` (`core/io.rs:134-140`). All steps up to version 29 (`core/model.rs:85`) were additive with defaults. The other four specs of this set each change the meaning or the place of existing fields, which this function cannot express.
9. There is no autosave and no crash recovery (review D1, second half). A search of `src-tauri/` and `src/` for autosave, recovery and journal code finds none. The first half of D1 is already fixed on `master`: saving writes a temporary file, keeps the previous content as `<name>.mdkproj.bak` and renames (`core/io.rs:42-48`, `:51-55`, `:65-116`).
10. The save state lives only in the webview. "Unsaved" is `revision !== savedRevision` in `src/stores/projectFile.ts:101-103`, with the known limit that undoing back to the saved content still shows unsaved (`src/stores/projectFile.ts:96-97`). The Rust side has no saved revision and no current file path, so an MCP or CLI client cannot ask whether there are unsaved edits. The file path is set only by the store's own actions (open `src/stores/projectFile.ts:140-145`, imports `:156`, `:172`, save-as `:193-196`); a project replaced from outside arrives as a `project_replaced` patch (`src/stores/document.ts:209`) that does not touch the path. A sibling session reported that saving after such a replace writes to the old path; this was not reproduced here.

### Build

11. `madake-core` is one crate of 55 public modules (`core/lib.rs:6-60`) with about 38,900 lines of production code and about 47,300 lines of tests in the same files (script count over `core/*.rs`, splitting each file at its test module). All core tests are in-crate: `crates/madake-core/tests/` holds only fixtures and golden files. A crate is the unit of compilation [S1], so a one-line change in any module rebuilds the library and then the whole test binary. The review measured 98 s for that rebuild and 182 s for a cold test build, on a loaded machine.
12. The modules do not form layers today. Counting `use crate::` in production code (comments and test modules removed), 36 of the 55 modules sit in one strongly connected component: every one of them reaches every other. A second component holds four modules (`panel_wiring`, `pdf`, `report_sheet`, `terminal_diagram`). The 36 are: `block`, `cable`, `caption`, `command`, `connector`, `frame_template`, `harness`, `leader`, `mate`, `model`, `net_tag`, `netlist`, `panel`, `parts`, `pin_groups`, `pin_wiring`, `plc`, `port`, `relay_xref`, `reports`, `shape`, `spice`, `stroke_font`, `svg`, `symbol`, `symbol_library`, `templates`, `terminal_chart`, `text_style`, `tidy`, `verify`, `wire_legend`, `wire_no`, `wire_note`, `wire_parts`, `xref`.
13. Heavy third-party crates are compiled for every consumer. `svg2pdf` and `pdf-writer` are used only by `core/pdf.rs`, `resvg` only by `core/raster.rs`, bundled SQLite (`rusqlite`) only by `core/parts.rs`, but they are plain dependencies of the one crate (`src-tauri/crates/madake-core/Cargo.toml`).

Some build work is already done and is not repeated here: `debug = "line-tables-only"` and `opt-level = 1` profiles are set (`src-tauri/Cargo.toml`), integration tests of `madake-mcp` and `madake-agent` are merged into one binary each (`src-tauri/crates/madake-mcp/tests/it.rs:1-4`), and `scripts/check-all.sh` runs four lanes in parallel against a 180 s budget.

## How established tools handle it

Undo and transactions:

- The command pattern keeps a stack of executed commands and undoes the latest [S2]. The memento pattern keeps snapshots of state instead [S3]. MadakeCAD uses the first for history and the second for rollback.
- KiCad groups changes in a `COMMIT`. `Modify` must be called before an item changes because the undo data is a copy of the item taken before the change; `Revert` restores from the copies [S4]. Undo there is per-item snapshot, not inverse commands, and restoring a copy does not go through creation checks.
- FreeCAD documents have named transactions (`openTransaction`, `commitTransaction`, `abortTransaction`) and a maximum undo stack size with a default of 20 [S5].
- Persistent data structures share unchanged parts between versions, so a clone copies a pointer and a change copies only the path to it [S6].

Autosave, backup and recovery:

- AutoCAD keeps the previous version as `<name>.bak` on save, and automatic save writes a separate temporary `.sv$` file at intervals, never the drawing itself. These files are deleted on normal close and remain after a crash [S7].
- LibreOffice separates "always create backup copy" from "save AutoRecovery information every N minutes" [S8].
- KiCad archives the project into backup files with limits on count, count per day, minimum interval and total size, and has a separate auto-save interval where 0 disables it [S9].
- EPLAN backs up a project into one packed file in a chosen backup folder, and restore is a separate command [S10].
- A write-ahead log appends changes and treats an appended commit record as the commit; a checkpoint folds the log into the main file later. SQLite's documentation notes that the extra files make it less suitable as an application file format [S11].
- POSIX `rename` replaces the target so that readers see either the old or the new file [S12]. On macOS, `fsync` alone does not guarantee that data has left the drive's cache; `F_FULLFSYNC` asks for that [S13].

Build structure:

- rustc reuses results inside a crate between builds (incremental compilation) [S14], but the crate stays the unit that is rebuilt and relinked [S1].
- The Cargo book lists the measures already taken here (reduced debug info, optimised dependencies) and recommends removing unused dependencies and features [S15]. Each file in `tests/` is a separate executable, and the book itself suggests merging them [S16].
- `cargo build --timings` shows which crates serialise a build [S17].
- matklad's guidance for large workspaces: a flat `crates/*` layout, and a wide crate graph (a vocabulary crate, independent feature crates, one leaf that ties them together) rather than a long chain, because width gives parallel builds and less rebuilding per change [S18][S19]. rust-analyzer keeps a few crates as API boundaries and keeps core crates free of IO [S20].
- cargo-nextest runs each test in its own process, with timeouts and partitioning; it does not run doctests [S21].

## Proposed design

### 1. History that cannot get stuck

Rule A, resolved commands. The history stores commands that contain every generated value. A command that creates something carries an optional id (`AddSheet { id: Option<SheetId>, .. }`); the engine fills it on first execution and stores the filled command as the forward command. Redo then re-creates the same ids. The plan stage audits every `Command` variant for values generated inside `apply` (ids, timestamps, automatic names) and applies the same rule.

Rule B, restore mode. Undo and redo are strictly last-in-first-out, so applying the inverse of the top entry returns the document to a state it was in before. That state was accepted once and must be accepted again. The engine therefore applies history commands in restore mode: checks of form still run (the sheet exists, the id is free), but checks that compare an entity with the rest of the document (reference targets, duplicates) do not. Forward commands from a user, an agent or MCP keep full validation. `revert_range` (`core/command.rs:508-546`) is not last-in-first-out and keeps full validation and its `RevertConflict` error.

Rule B removes the cause of D13 instead of the symptom. The document was allowed to reach a state where a note points at a deleted target; whether that state should be allowed at all belongs to the device and connection specs (they define which references are checked on delete). The engine must be able to return to any state it has been in, whatever the answer.

Rule C, a failed undo is a bug and says so. If an inverse still fails in restore mode, the engine returns a distinct error (`CoreError::HistoryCorrupt`) and removes that entry and everything below it from the undo stack, because entries below assume a state that can no longer be reached. The redo stack is kept. The user sees one message that older steps can no longer be undone. A stack that looks usable but fails on every attempt is the worst outcome. (Decision 2.)

Rule D, a history limit. The undo stack holds at most N entries; the oldest are dropped. (Decision 3.)

Invariant test for all of this: for generated command sequences, undoing everything yields a project equal to the start, and redoing everything yields a project equal to the end, ids included.

### 2. Rollback without copying the project

`apply` already returns the inverse of each command it applies (`core/command.rs:658`). `apply_all` can therefore roll back a half-applied batch by applying the inverses collected so far, in reverse order, in restore mode, instead of restoring a full copy. Cost is then proportional to the edit. This needs no change to the data structures and no new dependency.

The alternative is to make the copy cheap by sharing sheets between versions (`Arc<Sheet>` with copy on write, or the structures in [S6]). It also makes "clone and release the lock" cheap for section 4, but it touches every place that mutates a sheet.

Neither is adopted without a number. The engine-fixing session was to measure the copy; no result was available when this draft was written. The plan starts with a benchmark of `Project::clone` and of one undo on the largest sample project, and adopts the inverse-based rollback if the copy is a visible share of the time of one edit. (Decision 1.)

During the change, tests run both paths and compare: after a forced failure at each position of a batch, the project equals the snapshot.

### 3. Patches

- On a lag error the forwarder sends one `ProjectReplaced` patch built from the current project and revision (the same shape `replace_project` already emits, `core/command.rs:418-423`), instead of continuing. The Link API SSE stream (`mcp/link_api.rs:1052`, `:1236`) does the same. Clients already handle that patch.
- Patch granularity (whole entities and whole lists per op, `core/command.rs:323-350`) stays as it is. The device and connection specs add table-level ops of the same kind. Finer patches are not needed by anything in this set.

### 4. Derived data and long calculations

A `Derived` cache sits beside the project in the engine: values computed from the project, each stored with the revision it was computed at. The first user is the netlist; the project netlist of the connection spec, the device table views of the device spec and the wire-number diagnostics follow.

- Stage one: one cache entry for the whole project, invalid when `revision` changes. This already removes the repeated extraction inside one verification or simulation call.
- Stage two: per-sheet entries keyed by a per-sheet revision that the engine raises when a command touches that sheet, so an edit on one sheet keeps the other sheets' results.
- A spatial index over entities is not proposed. No measurement shows hit-testing or netlist extraction on one sheet to be a bottleneck; the plan adds a benchmark and stops there unless it shows a need.

Long calculations (solver, exports, drafting) take what they need under the lock, release it, compute, and return a result tagged with the revision it was computed from. The caller compares that revision with the current one; the electrical spec's result state uses the same tag to mark a result as stale. With section 2's inverse-based rollback the project copy here is the only full copy left; with shared sheets it is cheap.

### 5. Migration chain on raw JSON

Loading becomes:

1. Parse the file into `serde_json::Value`.
2. Read `format_version`. Reject a newer file as today (`core/io.rs:145-159`).
3. Run each step from the file's version to the current one. A step is registered in one table with its target version and a one-line description, and has one or both of two parts.
   - A raw part, `fn(&mut Value) -> Result<()>`, for changes of shape: renaming, moving or retyping a field.
4. Deserialise the result into `Project`.
5. Run the typed parts, `fn(&mut Project) -> Result<()>`, in version order. A typed part is for a step that needs derived data such as nets or symbol categories (the device, terminal strip and wire number migrations do). The old field it reads stays in the struct as a legacy field that is read but never written, and the part empties it. A typed part may use only the project itself and the bundled symbol library, never user folders, the parts database or the network, so the same file migrates the same way on every machine. The plan must check that a project file carries every symbol definition a typed part needs.

Rules:

- A legacy field is removed from the struct by a later raw part, once no typed part reads it.
- Additive changes with a default still need a table entry (it may be empty), so the table is the full history and replaces the doc comment at `core/model.rs:11-84` as the record.
- Each step has a fixture file of the previous version under `tests/fixtures/` and a test that opens it and checks the migrated content. One such fixture exists (`format27-drawing.mdkproj`).
- Steps never delete information they cannot place: unknown or unplaceable values move to a `migration_notes` list in the project (shown once after opening) rather than vanish.
- A migrated file is not written back until the user saves. The first save keeps the old file as `.bak` through the existing path (`core/io.rs:94-107`). Because the next save overwrites that `.bak`, the first save after a step marked "changes meaning" also keeps `<name>.v<old>.mdkproj.bak`, which later saves do not touch. (Decision 6.)

This is a prerequisite of the other four specs. The format number each of them takes is assigned when its branch merges, not in the spec; see the order document.

### 6. The document session owns the file state

`SharedDoc` (`mcp/lib.rs:50-58`) gains the file state next to the engine:

- `path: Option<PathBuf>`, the file the document was opened from or last saved to.
- `saved_revision: Option<u64>` and a content hash taken at save, so "unsaved" is true only when the content differs from the saved content. This removes the limit noted at `src/stores/projectFile.ts:96-97`.
- `recovery_id: Uuid`, see section 7.

Every way of opening, importing, creating and saving (Tauri commands `tauri/lib.rs:350-358`, Link API `mcp/link_api.rs:519-540`, MCP tools `mcp/lib.rs:1284`, `:1300`) goes through one function on the session that updates this state and emits a `doc:file` event with path and unsaved flag. The webview store mirrors the event instead of keeping its own truth. `madake status`, the MCP status tool and the Link API status route report path and unsaved flag.

This is session state, not document content, so it is not a `Command` and is not undoable.

### 7. Autosave and recovery

Model: AutoCAD's and LibreOffice's separation [S7][S8]. Autosave never writes the user's file.

- Where: a recovery folder in the application data directory, one file per open document: `<recovery_id>.mdkproj` plus `<recovery_id>.json` (original path, time, application version, revision). Untitled documents are covered the same way.
- When: a timer in the Tauri process. A recovery file is written when the revision differs from the last one written and either the interval has passed or a number of edits has accumulated. (Decision 4.)
- How: the same temp-file-and-rename writer as save (`core/io.rs:65-116`), without the `.bak` step. The project is serialised under the engine lock and written after it is released.
- Clean end: after a successful save the recovery file is rewritten or removed; on a normal close with no unsaved edits it is removed.
- Start: the application lists recovery files that no running instance owns (ownership by a lock file held open by the owning process). For each, it offers: open the recovered version, open the saved file, or discard. A recovered document opens as unsaved with its original path remembered; nothing overwrites the saved file until the user saves, and that save keeps the `.bak`.
- The agent chat history saved next to the project (`tauri/lib.rs:350-358`) is not part of recovery in the first stage.

A command journal (append each resolved forward command; recover by loading the last snapshot and replaying) would bound loss to the last edit instead of the last interval. It depends on rule A of section 1 and on every command being replayable without the network or the parts database. It is described here as a later option and is not proposed now.

Durability details for the plan to settle by reading the standard library source, not by guessing: whether `File::sync_all` on macOS already requests a full flush [S13], and adding a sync of the parent directory after the rename on Unix (none exists in `core/io.rs:65-130`).

### 8. Crate layout

Two stages. Stage A needs no change to module code beyond visibility. Stage B needs the cycles cut first.

#### Stage A: three leaf crates behind a facade

Measured fact: the modules outside the large component can leave without cutting any cycle. Grouped as below, each group depends only on the rest, and the groups do not depend on each other.

| New crate | Modules | Production lines | Test lines |
|---|---|---|---|
| `madake-layout` | `arrange`, `draft` (with `draft_channel` and the three `draft_*_tests` files), `draft_check`, `route` | 5,827 | 10,946 |
| `madake-interop` | `dxf`, `kicad` | 3,112 | 2,069 |
| `madake-output` | `pdf`, `raster`, `report_sheet`, `terminal_diagram`, `panel_wiring` | 1,782 | 1,989 |
| `madake-base` (the rest, 44 modules) | everything else | 28,169 | 32,261 |

`madake-core` stays as a thin facade crate that re-exports `madake-base` and adds `pub use madake_layout::{arrange, draft, draft_check, route};` and the like, so `madake_core::draft::...` keeps resolving in `madake-mcp` and the Tauri crate without edits there. `madake-cli` and `madake-agent` do not depend on the core at all and are unaffected.

What Stage A changes:

- A change in a layout, interop or output module no longer rebuilds or retests the base. Those three groups hold 32% of the test lines (15,004 of 47,265), including the drafting tests that the review measured as the most expensive.
- A change in the base still rebuilds everything above it, but the base test binary no longer contains the leaf tests.
- `svg2pdf`, `pdf-writer` and `resvg` move to `madake-output`. `rusqlite` stays in the base until Stage B.
- The three leaf crates build in parallel with each other [S18].

Work items found by measurement:

- About 28 `pub(crate)` items of the base are used by the leaf modules (regex count; for example `svg::text_advance`, `svg::LABEL_FONT`, `reports::csv_row`, `terminal_chart::terminal_sort_key`). They become `#[doc(hidden)] pub` or move behind a small public function.
- Three base test modules use leaf modules: `block` tests use `kicad`, `cable` tests use `report_sheet`, `frame_template` tests use `pdf`. Those tests move to the leaf crate.
- No leaf module has an `impl` for a base type, so the orphan rule does not block the move (checked by listing `impl` lines in the eleven files).
- Fixtures: `draft` tests read `tests/fixtures/draft-source.mdkproj` through `CARGO_MANIFEST_DIR` (`core/draft.rs:924`); the fixtures used by a leaf move with it.
- `scripts/gen_spec.py` reads test sentences from source files; its file list must follow the moves, and the generated specification must come out unchanged apart from ordering.

No build time is promised. The plan records `cargo build --timings` [S17] and the wall time of "touch one base file, run base tests" and "touch one layout file, run layout tests" before and after, on an idle machine, and Stage B is decided from those numbers.

#### Stage B: layers inside the base

Target layers, each a crate, lower ones never naming higher ones:

1. `madake-model`: `geometry`, `model`, `shape`, `caption`, `stroke_font`, `harness`. Data only.
2. `madake-symbols`: `symbol`, `symbol_library`, `block`, `connector`, `templates`, `text_style`.
3. `madake-net`: `netlist`, `mate`, `wire_no`, `cable`, `pin_wiring`, `port`, `xref`, `net_tag`, `tidy`, `pin_groups`, `terminal_chart`, `relay_xref`.
4. `madake-reports`: `wire_note`, `wire_parts`, `wire_legend`, `panel`, `plc`, `reports`, `leader`, `frame_template`.
   `madake-parts` beside it: `parts` (the SQLite parts database), once it no longer reaches up (last row of the table below).
5. `madake-engine`: `command`, `io`, `variants`, `macros`.
6. `madake-check`: `verify`, `spice`, `sim`, `ngspice`.
7. `madake-render`: `svg`, `search`, `cable_run`.

Among the 44 base modules the script counts 254 module-to-module dependencies; 184 of them cross the proposed crates and 30 point upward. They fall into a few repeated causes, each with one fix:

| Cause | Examples | Fix |
|---|---|---|
| Model types that live in a feature module | `model` uses `block` (`core/model.rs:844-845`), `plc::PlcSheetOptions` (`core/model.rs:172`), `shape` (`core/model.rs:1439`); `shape` uses `text_style` (`core/shape.rs:15`, `:33`) | Move the stored types into `madake-model`; the feature module keeps the behaviour. |
| `Diagnostic` and `Severity` defined in `verify` | `mate` (`core/mate.rs:23`), `panel` (`core/panel.rs:27`), `relay_xref` (`core/relay_xref.rs:22`), `port` (`core/port.rs:9`), `cable` (`core/cable.rs:19`), `terminal_chart` (`core/terminal_chart.rs:16`) | Move both types to `madake-model`. The wire-number and electrical specs add diagnostics and need the same home. |
| Text metrics, bounds helpers and drawing constants in `svg` | `symbol` (`core/symbol.rs:285`), `net_tag` (`core/net_tag.rs:19`), `wire_note` (`core/wire_note.rs:117`, `:120`), `relay_xref` (`core/relay_xref.rs:527`, `:763`, `:795`), `xref` (`core/xref.rs:89`, `:431-439`), `leader` (`core/leader.rs:55`), `text_style` (`core/text_style.rs:110`, `:127`), `frame_template` (`core/frame_template.rs:683`, `:701`) | A small `metrics` module in `madake-model` or `madake-symbols` holds text measurement, the bounds and anchor helpers these lines use, and the shared sizes; `svg` uses it. `frame_template`'s use (`effective_rev`) moves with the frame code. |
| Geometry helpers in `netlist` and `tidy` | `text_style` uses `netlist::transform_local` (`core/text_style.rs:106`), `connector` uses `netlist::rotate_arc_angles` (`core/connector.rs:191`); `block` and `symbol_library` use `tidy` | Move the helpers to `geometry`. |
| Feature modules that build commands | `templates` (`core/templates.rs:38`), `plc` (`core/plc.rs:16`) | The function that returns `Vec<Command>` moves to `madake-engine`; the feature module returns plain data. |
| Mutual use between neighbours | `netlist` and `mate` (`core/netlist.rs:396`), `netlist` and `wire_no` (`core/netlist.rs:242`), `spice` and `verify` (`core/spice.rs:127`, `:193`; `core/verify.rs:315`, `:330-332`), `reports` and `terminal_chart` (`core/terminal_chart.rs:14`, `core/reports.rs:276-279`), `symbol` and `block` / `symbol_library` (`core/symbol.rs:1678-1680`, `:1736`, `:1749-1750`, `:1855`) | Kept in the same crate (all but `reports` and `terminal_chart` are, in the list above) or split by moving the shared type down. |
| Net-level modules that call report helpers | `cable` (`core/cable.rs:17`), `xref` (`core/xref.rs:614`) use `reports::csv_row` and `endpoint_label`; `relay_xref` uses `wire_note` types (`core/relay_xref.rs:23`); `terminal_chart` uses `reports` (`core/terminal_chart.rs:14`) | Move the small helper (`csv_row`) down to the model layer; move the caller's report-writing function up into `madake-reports`. |
| `parts` reaching up | `core/parts.rs:115-119`, `:587-588`, `:622` use `panel`, `plc`, `reports` | The parts database (SQLite) becomes its own crate that knows only `madake-model`; the callers pass what it needs. This also confines `rusqlite`. |

Stage B is done as a sequence of small moves inside the single base crate first: each row of the table is one or more commits that remove upward `use` lines, checked by a script that fails when a lower module names a higher one. Only when a layer has no upward edge is it extracted, bottom first: `madake-model`, then `madake-symbols`, then `madake-net`, and so on. The app builds and all tests pass after every commit.

The redesigns in the other specs move the same code (the device spec rewrites parts of `symbol`, `relay_xref`, `reports`; the connection spec rewrites `netlist`, `cable`, `terminal_chart`). Stage B's cuts therefore run before or together with those stages, not after; see the order document.

Whether Stage B goes all the way to seven crates is decided from Stage A's measurements. (Decision 5.)

### 9. Tests

- Each crate's tests stay in-crate next to the code, as the project rule "tests are the specification" expects.
- Tests that need several layers (for example drafting against the real symbol library and netlist) live in the highest crate involved, not in a lower one with a dev-dependency upward. A lower crate with a dev-dependency on a higher crate would recreate the rebuild chain for tests.
- `cargo-nextest` [S21] is not adopted in this spec. It is an option once the crates are split, and it would change `scripts/check-all.sh` and the CI.

## File format and migration

This spec changes how files are migrated, not what they contain.

- No `format_version` bump is needed for sections 1 to 4 and 6 to 9: history, caches, session state and recovery files are not stored in `.mdkproj`.
- Section 5 introduces `migration_notes: Vec<MigrationNote>` on `Project` (empty by default, cleared when the user dismisses it). That is one additive bump, taken with the first real migration step rather than on its own.
- Optional `id` fields on creating commands (section 1) change the JSON shape of `Command`, not of the project. Old command JSON without the field keeps working; `madake exec` files, MCP calls and macros need no change.
- Recovery files are ordinary `.mdkproj` files at the current format version, so an older or newer application treats them by the normal version rule.

## Commands

All document edits still go through `Command` and `Engine::execute`. This spec adds no way around it.

| Command | Change | Inverse |
|---|---|---|
| `AddSheet` | gains optional `id`; the engine fills it before recording | `RemoveSheet` with that id (as today) |
| Other creating commands found by the audit | same optional id or value | unchanged |
| `DismissMigrationNotes` (new) | clears `Project.migration_notes` | `RestoreMigrationNotes { notes }` (new, also the general "set" form) |

Engine API changes that are not commands: restore mode inside `undo`/`redo`, inverse-based rollback in `apply_all`, the history limit, `Derived`, per-sheet revisions, and the session's file state. `Engine::execute`, `execute_batch`, `undo`, `redo` and `revert_range` keep their signatures.

## Effects

- Netlist, reports, verification, simulation: same results; they read through `Derived` and stop recomputing. Results gain the revision tag of section 4.
- MCP tools: unchanged signatures. `open_project`, `save_project` and the import tools update the session's file state; the status tool reports path and unsaved flag. After a lag, clients receive a full replace.
- Link API: `/commands`, `/load`, `/save` unchanged in shape; the status route gains `path` and `unsaved`; the SSE stream can deliver a `project_replaced` patch after a lag.
- CLI: `madake status` prints path and unsaved flag. `madake open` and `madake save` behave the same and now move the webview's path with them.
- FreeCAD add-on: no change. `mech_links` are document content and are covered by migration and recovery like the rest. A recovered document keeps entity ids, so links stay valid.
- KiCad and DXF import and export: code moves to `madake-interop`; behaviour is unchanged. Imports open as untitled, unsaved documents through the session function.
- Webview: `projectFile` store mirrors `doc:file`; the title bar star follows the content hash; a recovery dialog at start (to be designed in OpenDesign before implementation, per the project's design workflow).
- Specification generator and checks: `scripts/gen_spec.py` and `scripts/check-all.sh` follow the crate moves; `check-all.sh`'s Rust lane lists the new crates.

## Staged rollout

Every stage leaves the application usable and all tests passing.

1. Migration chain on raw JSON with the step table and fixture rule (section 5). No visible change. Prerequisite for the other specs.
2. Resolved commands and restore mode (section 1, rules A and B), with the generated-sequence invariant test and the audit of creating commands. Fixes D13.
3. Crate Stage A (section 8), with before and after timings recorded in the plan.
4. Session file state and `doc:file` (section 6); lag resync (section 3).
5. Autosave and recovery (section 7).
6. `Derived` stage one and revision-tagged long calculations (section 4).
7. History limit and rule C (section 1). Rollback benchmark, then inverse-based rollback if the number calls for it (section 2).
8. Crate Stage B cuts and extractions (section 8), interleaved with the other specs' stages.
9. `Derived` stage two (per-sheet), if stage six's numbers still show repeated work.

Stages 1, 2 and 3 touch different files (`io.rs`; `command.rs`; manifests and `lib.rs`) and can run in parallel. Stage 3 should merge at a quiet moment because it moves files that every other branch touches.

As built (2026-12-27, screen 37): stage 1 reports what a step did as `Patch.notes` (texts, unchanged for the CLI and
the Link API) plus `Patch.conversion`, which gives each note a kind (`needs_check`, `changed`) and the name of the
versioned copy the first save will keep. Borrowed wire numbers are `changed`; relay terminal numbers are
`needs_check`, because the note asks for a check against the part. Sheet names are trimmed, and empty or used names
are refused by the engine (`add_sheet`, `rename_sheet`, `duplicate_sheet`); undo and redo restore old names as they
were. Generated names (PLC pages, tidy variants, copies) take a free number. The last sheet cannot be removed, and
reverting an agent turn is refused when it would leave no sheet or repeat a name. `restore_sheet` does not check.

As built (2026-12-27, stage 7):

- Rule C was already done in stage 2. Rule D: 200 entries (`madake-base/src/history.rs`). `undo_depth` also counts
  dropped entries, because agent turns remember depth ranges. `revert_range` returns `RevertConflict` for a range
  whose edits of that origin were dropped, instead of reverting part of a turn.
- Benchmark `madake-base/tests/engine_copy_cost.rs` (release, Apple Silicon 12 cores, load average 17 to 67 from
  other builds, median of 31). Before, at 200 sheets and 40,000 wires: clone 6.3 ms, drop 3.7 ms, one edit 19.9 ms,
  the same edit as a batch 33.9 ms, undo 12.5 ms, redo 12.4 ms. At 50 sheets and 10,000 wires: batch 7.3 ms against
  3.8 ms, undo 2.5 ms. The copy was about 30% of a batch edit and most of an undo, so the gate of decision 1 is met.
- After: batch 21.5 ms (one edit 21.2 ms), undo 0.94 ms, redo 0.93 ms; at 10,000 wires 4.0 ms, 0.09 ms, 0.09 ms.
- `apply_all` skips the copy only when every command is listed in `madake-base/src/rollback.rs` (add, update, delete,
  move, rename sheet and the restore commands these leave). A listed command changes nothing when it fails and its
  inverses restore the drawing exactly. All other commands keep the copy, so a new command is safe by default.
  `revert_range` still takes its own copy, which it needs for its checks. Unit tests compare every rollback with a
  full copy.
- Not changed: a single `execute` never copied the drawing for rollback, and a snapshot held by a running
  calculation still makes the next edit copy it.
- After review (2026-12-28): stepping through history writes stored values back as they were (a fixed mark on a wire
  without a number, a FreeCAD link that named the part before it was placed). `set_wire_numbers` with numbers per
  connection sets all or none. `HistoryCorrupt` keeps `undo_depth`, so an older agent turn is refused and cannot
  reach newer edits. A rollback that fails no longer panics while the engine lock is held: the engine takes back what
  it can, drops the history, advances the revision (the screen then reads the drawing again) and returns
  `HistoryCorrupt`. A refused edit that cannot be taken back is kept and recorded.

As built (2026-12-27, stage 8): no further cut. One line changed in `madake-base/src/command.rs`, then
`cargo test --workspace --no-run --timings` (3 jobs, 12 cores, load average 9 to 12):

| Unit | Time |
|---|---|
| whole build | 120 s |
| `madake-base` library | 80 s |
| `madake-base` library test binary (in parallel with the library) | 120 s |
| every other crate and test binary together | each 4 s or less, mostly under 1 s |

- The rebuild is `madake-base` itself. Only a cut inside it can shorten this.
- The one cut that is nearly mechanical is `madake-model` (the model layer, already checked by
  `scripts/check_layers.py`). It holds 4,300 of 60,000 production lines and 1,200 of 53,000 test lines of the base, so
  a change elsewhere in the base would save roughly 7% of the library build and 2% of the test lines. That is not a
  clear gain, and it was not measured by doing the cut.
- A large gain needs the engine, check and render layers apart, which needs the upward uses in the table of section 8
  removed first. That is design work in modules other branches are changing, not a mechanical cut.
- Not measured: whether `opt-level = 1` for `madake-base` in the dev profile (`src-tauri/Cargo.toml`) is still worth
  its compile time now that the drafting tests live in `madake-layout`.

As built (2026-12-27, stage 9): not built. Measured with `madake-base/tests/derived_cost.rs` (release, loaded
machine, median of 5) after one edit:

| Sheets / wires | edit | one sheet's netlist | all sheets' netlists | shown netlist | shown wire numbers | connection listing | wire list | project verification |
|---|---|---|---|---|---|---|---|---|
| 1 / 200 | 0.04 ms | 0.6 ms | 0.6 ms | 0.7 ms | 0.8 ms | 1.3 ms | 1.7 ms | 11 ms |
| 20 / 4,000 | 1.4 ms | 0.6 ms | 12.5 ms | 0.7 ms | 0.8 ms | 31 ms | 36 ms | 229 ms |
| 100 / 20,000 | 8.3 ms | 0.7 ms | 62 ms | 0.7 ms | 0.8 ms | 253 ms | 198 ms | 1,691 ms |

- What the active sheet shows stays under 1 ms at any project size.
- Netlists of untouched sheets are recomputed by project-wide values, but they are at most 62 ms: about a quarter of
  the connection listing, a third of the wire list and 4% of the verification. Those run outside the document lock.
- A per-sheet cache needs a per-sheet revision for every command and every input a sheet's netlist depends on
  (project devices and terminal strips, user symbols), in the engine and both `derived` modules. That is not a
  contained change for this gain.
- Open for later: the connection listing and the verification grow faster than the netlists. A profile of those two
  is the next step if large projects feel slow. The canvas asks for the connection listing after each edit when
  connection lengths are printed.

## Test plan

Each test carries the two-line English and Japanese specification sentence the project requires.

- History: generated command sequences undo to the start and redo to the end with equal ids; undo after "delete a target, then delete the note that pointed at it" restores the note; redo after `AddSheet` followed by edits on that sheet succeeds; `revert_range` still reports a conflict for an invalid revert; a forced inverse failure returns `HistoryCorrupt`, clears older undo entries and keeps redo; the history limit drops the oldest entry.
- Rollback: for each position in a batch, a forced failure leaves the project equal to its state before the batch.
- Patches: a receiver that falls more than the channel capacity behind receives a full replace and ends equal to the engine's project.
- Migration: one fixture per format step opens and matches the expected content; a newer file is rejected with the existing message; an unplaceable value appears in `migration_notes`; the first save after a meaning-changing step leaves the versioned backup and a later save does not overwrite it.
- Session state: open, import, new, save and save-as each set path and unsaved flag as specified, from Tauri, MCP and the Link API alike; undoing back to the saved content clears the unsaved flag.
- Autosave: no recovery file is written without an edit; one is written after the interval with an edit; saving removes or refreshes it; a recovery file left by a killed process is offered at start and one owned by a live instance is not; opening a recovered document does not change the saved file; a failed recovery write does not disturb the open document.
- Derived data: one verification call extracts the netlist once; an edit invalidates it; a result computed at an older revision is reported as stale.
- Crates: a script test that fails when a module of a lower layer names a higher one; the generated specification is unchanged by the moves.

## Decisions for the user

Decided on 2026-12-27: the user approved the redesign; every recommendation below is adopted. The decisions that depend on a measurement (1, 3 and 5) keep their gate: measure first, record the number in the stage's plan, then follow the rule stated in the recommendation. Autosave and recovery (stage 5) were already built on 2026-12-25; that stage only checks what is left against section 7.

1. Rollback without a full copy.
   (a) Inverse-based rollback in `apply_all`. No data structure change; depends on rule B.
   (b) Shared sheets (`Arc<Sheet>`, copy on write). Also makes snapshots for long calculations cheap; touches every sheet mutation.
   (c) Keep the full copy.
   Recommendation: (a), gated by the benchmark: it is built only if the copy is a visible share of one edit on the largest sample project, and (c) stays until then. (b) is reconsidered only if section 4's snapshots also show up in measurements.

2. What happens when an undo still fails.
   (a) Report `HistoryCorrupt`, drop that entry and older ones, keep redo.
   (b) Keep the entry and block, as today.
   (c) Skip the entry and continue with older ones.
   Recommendation: (a). (c) can produce a document that never existed; (b) is the present defect.

3. History limit.
   (a) No limit, as today.
   (b) A fixed count per document (FreeCAD's default is 20 [S5]).
   (c) A count with a setting.
   Recommendation: (b) with 200 entries, since entries are small except sheet removals; revisit if memory measurements disagree. The number is a proposal, not a measurement.

4. Autosave location and timing.
   (a) Application data folder, every 2 minutes or 50 edits, whichever comes first, only when changed.
   (b) Next to the project file as a hidden file.
   (c) Off by default.
   Recommendation: (a). It works for untitled documents and read-only or shared folders, and it never leaves files in the user's project folder. The interval is a setting; 0 disables, as in KiCad [S9]. The two numbers are proposals.

5. How far to split the crates.
   (a) Stage A only.
   (b) Stage A, then the Stage B cuts inside the base without extracting crates.
   (c) Stage A and full Stage B (seven base crates and the parts crate).
   Recommendation: commit to (b) now and decide (c) from Stage A's timings. The cuts in (b) are worth doing regardless, because the other specs need `Diagnostic` and the stored types in a low layer.

6. Extra backup at a meaning-changing migration.
   (a) Keep `<name>.v<old>.mdkproj.bak` once per such migration.
   (b) Rely on the single `.bak`.
   Recommendation: (a). The device and connection migrations rewrite references and terminal data; a user who notices a problem a few saves later needs the original.

7. Command journal for recovery.
   (a) Not now; snapshot autosave only.
   (b) Build it with autosave.
   Recommendation: (a). It depends on every command being replayable, which rule A only starts.

## Sources

- [S1] The Rust Reference, "Crates and source files". https://doc.rust-lang.org/reference/crates-and-source-files.html
- [S2] Wikipedia, "Command pattern". https://en.wikipedia.org/wiki/Command_pattern
- [S3] Wikipedia, "Memento pattern". https://en.wikipedia.org/wiki/Memento_pattern
- [S4] KiCad source documentation, "COMMIT Class Reference". https://docs.kicad.org/doxygen/classCOMMIT.html
- [S5] FreeCAD source documentation, "App::Document Class Reference" (older copy). https://free-cad.sourceforge.net/SrcDocu/d8/d3e/classApp_1_1Document.html
- [S6] `im` crate documentation. https://docs.rs/im/latest/im/
- [S7] Autodesk, "About Creating and Restoring from Backup Files" (AutoCAD LT 2022 help). https://help.autodesk.com/cloudhelp/2022/ENU/AutoCAD-LT/files/GUID-F930FDF6-0AAB-439E-8D14-6AC90BC4596F.htm
- [S8] LibreOffice Help, "Saving Documents Automatically". https://help.libreoffice.org/latest/en-US/text/shared/guide/doc_autosave.html
- [S9] KiCad 9.0 documentation, "KiCad (project manager)", common preferences. https://docs.kicad.org/9.0/en/kicad/kicad.html
- [S10] EPLAN Platform 2025 help, "Data Backup: Principle". https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/bakbackupdlggui_k_prinzip.htm
- [S11] SQLite, "Write-Ahead Logging". https://www.sqlite.org/wal.html
- [S12] The Open Group Base Specifications Issue 7, `rename`. https://pubs.opengroup.org/onlinepubs/9699919799/functions/rename.html
- [S13] Apple, "Mac OS X Manual Page For fsync(2)". https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/fsync.2.html
- [S14] Rust Compiler Development Guide, "Incremental compilation". https://rustc-dev-guide.rust-lang.org/queries/incremental-compilation.html
- [S15] The Cargo Book, "Optimizing Build Performance". https://doc.rust-lang.org/cargo/guide/build-performance.html
- [S16] The Cargo Book, "Cargo Targets". https://doc.rust-lang.org/cargo/reference/cargo-targets.html
- [S17] The Rust Performance Book, "Compile Times". https://nnethercote.github.io/perf-book/compile-times.html
- [S18] Alex Kladov, "Fast Rust Builds" (2021-09-04). https://matklad.github.io/2021/09/04/fast-rust-builds.html
- [S19] Alex Kladov, "Large Rust Workspaces" (2021-08-22). https://matklad.github.io/2021/08/22/large-rust-workspaces.html
- [S20] rust-analyzer book, "Architecture". https://rust-analyzer.github.io/book/contributing/architecture.html
- [S21] cargo-nextest home page. https://nexte.st/

Not confirmed and not relied on: where KiCad writes auto-save files and how it offers recovery; AutoCAD's default autosave interval and its recovery manager; whether EPLAN writes its project database continuously.
