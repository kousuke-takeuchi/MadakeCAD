# Device table (stage 1 of the device model)

Spec: `docs/superpowers/specs/2026-12-25-device-model-design.md`. Reports, numbering rules and the interface do not
change. Stage 2 (numbering, rename, `device.tag_duplicate`) waits for the approval of its screen.

## Steps

1. Types in the model layer (`device.rs`), fields on `Project`, `SymbolInstance`, `Footprint`, `PlcAssignment`.
   The format number lives in one place, `device::DEVICE_TABLE_FORMAT`.
2. `device_table.rs`: `device_index`, the migration (typed part of the step), the load repair `normalize`, the
   reconciliation after every edit, the footprint and PLC links.
3. Engine: reconcile once per execute / batch / revert; `restore_devices` for undo and redo; patches
   `device_upserted` / `device_removed`.
4. Webview types and patch handling.
5. Tests: fixture of the previous format, engine behaviour, the generated edit series with the invariants and reverts.

## Rules that the spec left open

- Device ids are derived from the id of the first symbol, so that opening the same old file twice gives the same file.
- Sharing uses the groups of the duplicate reference check (relay with at most one coil, mate halves, block views,
  one PLC module, one kind of through symbol). The migration uses bundled and generated symbol definitions only.
- Renaming every symbol of a device to a free reference renames the device (id and parts stay). Moving to a
  reference that another device has joins it when it can be shared; an emptied device is removed. Only a deletion
  keeps an emptied device that has a part.
- A new edit never refuses a duplicate tag in this stage: the symbol gets another device with the same tag.
- `parts` and `kind` follow the values and kinds of the symbols (`value` stays the authority until stage 2).
- An orphan device (part, no symbol) is taken over only by a new symbol of the same kind, not by a renamed one. It is
  in the file only: no report, list or check reads it, and no screen shows it before stage 2.
- References swapped or shifted in one batch rename the devices; no device takes another's part.
- A device used only on a comparison sheet goes away with the sheet, even when it has a part.
- The spec section "Stage 1 as built" records the load rule, mixed groups and joining later.

## Changing the format number

The step does not depend on other steps: it reads symbols, footprints and PLC rows only, and running it on a file that
already has devices changes nothing. To renumber it:

1. `device::DEVICE_TABLE_FORMAT` (the constant, the step table and the tests follow it). Keep the step after the other
   one in `io::MIGRATION_STEPS`, and `FORMAT_VERSION` equal to the last step.
2. The version list above `model::FORMAT_VERSION` (one line).
3. `docs/internal/data-model.md` (`format_version`, the history row) and `docs/10-automation-api(.ja).md` ("format 35",
   "形式35").

The fixture `before-device-table.mdkproj` keeps its number: it is a file of an older format either way.

## Deferred

- Migration step 5 (relay function templates and their terminal numbers) moves to stage 3. Until the resolver of
  stage 3 exists, contact numbers are still derived from the reading order, so numbers stored now would go stale as
  contacts move. Stage 3 must generate them from the order at that time for every device without functions.
- `DeviceContent`, `AddDevice` / `UpdateDevice` / `PlaceFunction` / `SetTagStyle` and their patches.
