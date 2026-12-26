# Derived cache and calculations outside the lock

Stage 6 of `docs/superpowers/specs/2026-12-25-engine-build-design.md`.

## Design

- `Engine` holds the drawing in an `Arc<Project>` (copy on write). `Engine::snapshot` clones the pointer only.
- `madake-base::derived::Memo` shares the connection table and the project netlist between calculations on one snapshot. The netlist and connection modules are not restructured.
- `madake-mcp::derived` remembers results per revision and request, computes each one once, and drops everything when the revision or an outside input (user symbol folder, ngspice) changes.
- `madake-mcp::operations` is the single path for Tauri IPC, Link API, MCP and the agent context. Heavy work runs on blocking threads.
- Save, autosave and the unsaved check serialise a snapshot outside the lock.
- Writes that depend on derived data keep their revision check.

## Out of scope

- Per-sheet revisions and sheet-level reuse across revisions (spec stage 2).
- Inverse-based batch rollback (spec decision 1a, stage 7).

## Tasks

1. Snapshot and memo in `madake-base`.
2. Result cache in `madake-mcp`, with concurrency tests that use channels.
3. Route Link API, MCP, agent context and save through snapshots.
4. Route Tauri commands; ignore late answers in the terminal editor store.
5. Architecture document and measurements.
