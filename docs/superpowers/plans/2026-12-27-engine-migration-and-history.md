# Engine stages 1 and 2: migration chain and history

Spec: `docs/superpowers/specs/2026-12-25-engine-build-design.md`, sections 1 and 5.

## State found in the code

Restore mode for undo/redo (rule B) and a redo that applies the inverse of the
inverse (so ids survive) already exist (commit 1e0aff3). This plan covers what is
left.

## Stage 1: migration chain (`madake-base/src/io.rs`)

1. One step table (`MIGRATION_STEPS`): target version, description, meaning flag,
   optional raw part, optional typed part. Parts may push `MigrationNote`s.
2. Loading parses into `serde_json::Value`, refuses a newer file, runs raw parts,
   deserialises, runs typed parts. `load_project_with_notes` returns the project,
   the opened version and the notes. No `FORMAT_VERSION` bump: notes are not stored.
3. Saving over a file whose version predates a meaning-changing step first copies it
   to `<name>.v<old>.mdkproj.bak`, once. The version is read from the file being
   replaced, so it also holds after recovery or save-as.
4. Test: old and new loading give the same project for the fixtures and for a
   generated file of every format version.

## Stage 2: history (`madake-base/src/command.rs`)

1. `AddSheet` takes an optional `id`; the engine fills it before recording.
2. Restore mode covers every check against the rest of the document (terminal level
   removal) and stores values as they were (blank sheet frame template).
3. A failed undo returns `HistoryCorrupt` and empties the undo stack; redo stays.
4. `revert_range` refuses to bring back a reference to a missing object.
5. Generated command sequences: undo all equals the start, redo all equals the end.
