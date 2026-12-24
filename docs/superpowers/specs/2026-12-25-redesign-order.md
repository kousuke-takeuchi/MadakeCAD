# Redesign order

Date: 2026-12-25
Status: draft for review.

This document orders the stages of the five redesign specs of 2026-12-25 and states what each one changes for the others. It makes no new design claim; every statement points to the spec that makes it.

| Short name | Spec | Review candidate |
|---|---|---|
| Engine | `2026-12-25-engine-build-design.md` | R5 |
| Device | `2026-12-25-device-model-design.md` | R1 |
| Connection | `2026-12-25-connection-model-design.md` | R2 |
| Number | `2026-12-25-potential-wire-number-design.md` | R3 |
| Electrical | `2026-12-25-electrical-model-design.md` | R4 |

"Device 1" means stage 1 of the device spec's "Staged rollout" section, and so on.

## Hard dependencies

These come from the "Prerequisite" lines of each spec's migration section and from its stage list.

- Every stage that changes the file needs the migration chain (Engine 1).
- Connection 3 and later need device ids (Device 1). Connection 1 and 2 change no file and need nothing.
- Connection 2 uses the terminal resolver of Device 3 to close the pin-number part of D5; without it the table still works with today's pin names.
- Number 3 needs the project netlist (Connection 1). Number 6 needs the connection table (Connection 2).
- Electrical 2 needs the device table (Device 1). Electrical 3 needs the connection table (Connection 2) and the lock-free calculation of Engine 6.
- Electrical 4 uses the potentials of Number 5.
- Autosave (Engine 5) needs the session file state (Engine 4).

## Order

### Wave 0: foundations (no visible change, or fixes only)

Run in parallel; they touch different files.

- Engine 1, migration chain (`core/io.rs`).
- Engine 2, resolved commands and restore mode (`core/command.rs`). Fixes D13.
- Engine 3, crate Stage A (manifests, `core/lib.rs`, file moves). Merge this at a quiet moment: it moves `arrange`, `draft`, `draft_check`, `route`, `dxf`, `kicad`, `pdf`, `raster`, `report_sheet`, `terminal_diagram` and `panel_wiring`, and any branch editing those files must rebase over a rename.
- Electrical 1, honest results. No file change, works on today's attributes.
- Connection 1, one netlist. No file change.

### Wave 1: the two tables everything else refers to

- Device 1, then Device 2. Device 1 is the first stage to take a `format_version` number.
- Connection 2, connection table (parallel with Device 1 and 2; it meets the device work only in `core/reports.rs`).
- Number 1, number table (parallel; its migration reads the old file's nets and does not need device ids).
- Engine 4 and 5, session file state and autosave (parallel; `mcp/lib.rs`, `tauri/lib.rs`, the webview store).
- The first Stage B cuts of the engine spec that the tables need: `Diagnostic` and `Severity` out of `verify`, stored types into the model layer. Do these before Device 1 and Number 1 add new diagnostics, so the new code is written against the final place.

### Wave 2: what the tables make possible

- Device 3 (functions and terminals), then Device 4 (derived outputs).
- Connection 3 (terminal strips as devices), then Connection 4 (connection data).
- Number 2 (states and modes), Number 3 (across sheets), Number 4 (formats).
- Electrical 2 (typed data).
- Engine 6 (derived cache, calculations outside the lock). It should land before Electrical 3.

### Wave 3

- Electrical 3 (project-wide DC), then Electrical 4.
- Number 5 (potentials), Number 6 (per connection).
- Connection 5 (net sequences), Connection 6 (cables as devices), Connection 7 (manufacturing outputs).
- Device 5 (aspects), Device 6 (FreeCAD link by device, KiCad unit, DXF tag).
- Electrical 5 and 6.
- Engine 7 to 9, decided by measurements as the engine spec states.

## What can run in parallel, and where it collides

Parallel work is limited by shared files more than by logic.

| File | Stages that edit it heavily | Rule |
|---|---|---|
| `core/model.rs` | Device 1, Number 1, Connection 3 and 4, Electrical 2 | Each adds its own types in a new module (`device.rs`, `wire_number.rs`, ...) and only a field on `Project` in `model.rs`. |
| `core/io.rs` and the migration table | every file-changing stage | One table entry per stage; the number is taken at merge time, never in a branch. Two branches both expecting "30" is the normal case and is resolved by the second one renumbering its step and fixture. |
| `core/command.rs` | every stage with commands; Engine 2 and 7 | New commands go in as new variants with their `apply` arm in the owning module where possible; Engine 2 merges first. |
| `core/netlist.rs` | Connection 1 and 2, Device 3, Number 1 and 3 | Connection 1 first; the others build on the project netlist function. |
| `core/reports.rs`, `core/terminal_chart.rs`, `core/panel_wiring.rs`, `core/plc.rs` | Connection 2, Device 3 and 4 | Connection 2 first (it deletes each report's own end resolution); Device 4 then changes what a row is counted by. |
| `core/verify.rs`, `core/spice.rs`, `core/sim.rs` | Electrical 1 to 3, the `Diagnostic` move | The move first, then Electrical 1. |
| `scripts/gen_spec.py` output | every stage | Regenerate at merge, never by hand. |

## What each spec invalidates in the others

- Device invalidates in Connection: ends are named by device and terminal, not by symbol reference text and pin name. Connection 1 and 2 are written before Device 3 and must keep end naming behind one function so the resolver can replace it. The connection spec's `ConnectionKey` is defined on terminals for this reason.
- Device invalidates in Electrical: ratings move from symbol attributes to `Device.electrical`. Electrical 1 reads attributes through one accessor, so Electrical 2 changes the accessor and not every check.
- Device invalidates in Number: nothing in the table. Line-reference formats (Number 4) read sheet zones, not devices.
- Device invalidates in the FreeCAD add-on: the link key for parts becomes the device id, with one release that accepts both (device spec, decision 5). Connection 4 writes lengths back per connection; both change the add-on and should ship in one add-on release.
- Connection invalidates in Number: after Connection 1, a number belongs to a project net, so the per-sheet printing of Number 1 becomes "once per sheet" in Number 3. After Connection 2, a net can carry more than one number (Number 6).
- Connection invalidates in Electrical: the per-sheet simulation deck (kept in Electrical 1 and 2) is replaced by a deck built from connections in Electrical 3. Per-sheet results after that are views.
- Number invalidates in Connection: the wire list's number column reads the number table, not `Wire.net`, from Number 1 on. If Connection 2 merges first it reads the old field through one function that Number 1 then changes.
- Engine invalidates in all: migrations are functions on raw JSON, so no spec may rely on `#[serde(default)]` alone for a moved field. History commands run in restore mode, so every new command's inverse must restore exactly what was there, including ids. Derived tables (device index, connection table, number diagnostics) are read through the cache, so they must be pure functions of the project.
- All invalidate in Engine: the Stage B layer list assumes today's modules. New modules from the other specs are placed in a layer when they are created (`device` in the model layer, connection table in the net layer, typed electrical data in the model layer, checks in the check layer), and the layering script of the engine spec's test plan enforces it.

## Stopgaps from the 2026-12-25 fix sessions

The six code-fixing sessions of the same day patch behaviour inside the present model. Where a stopgap and a redesign stage cover the same ground, the stage replaces the stopgap's code and keeps its tests:

- Reference numbering across sheets (U4) and duplicate references (D15): replaced by Device 2.
- Jumpers in the netlist and reports following a net (D2, D6, D7): replaced by Connection 1 and 2, as the connection spec's "Convergence of today's stopgaps" paragraph states.
- Wire-number handling on split and merge (D8, D9): replaced by Number 1 and 2.
- Unit parsing and unconverged results (D10 to D12): Electrical 1 is the same work done once; if the stopgap already matches it, Electrical 1 shrinks to the status model.
- Undo and redo (D13): replaced by Engine 2.

## Decisions for the user

1. **First file-changing stage.** (a) Device 1. (b) Number 1. Recommendation: (a). Connection 3 and Electrical 2 wait on it, nothing waits on Number 1.
2. **Crate Stage A timing.** (a) Immediately after the fix sessions' branches merge, before any redesign branch starts. (b) Later, between waves. Recommendation: (a). It is a pure move, and every later branch then benefits and none has to rebase over it.
3. **One plan per spec or one per wave.** (a) One implementation plan per stage, written when the stage is next. (b) One plan per spec up front. Recommendation: (a). Later stages depend on measurements and on decisions taken in earlier ones.
