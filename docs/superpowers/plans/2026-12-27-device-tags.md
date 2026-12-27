# Tags and derived outputs (stages 2 and 4 of the device model)

Spec: `docs/superpowers/specs/2026-12-25-device-model-design.md`. Screen: `design/opendesign/screens/32-device-reference.html`.
No file format change: the fields of stages 1 and 3 hold everything.

## Stage 2 (tags)

1. `madake-base/src/device_edit.rs`: `UpdateDevice`, `RenumberDevices`, `MoveToDevice`, the internal undo command
   `RestoreTags`, project-wide numbering (`next_reference`), the renumbering plan that the dialog previews.
2. Engine: number a new symbol that has no reference; after every edit, refuse a tag that more placed devices use
   than before (old files with duplicates keep opening and editing).
3. Verification: `erc.duplicate_reference` becomes `device.tag_duplicate`, counted in devices.
4. Webview: `deviceReference.ts` (states of screen 32), rows in the properties panel, the renumbering dialog,
   context menu and F2 in the device tab, ribbon entry.

## Stage 4 (derived outputs)

1. Bill of materials: one unit per device and per part of the device.
2. Relay grouping, device tree, sites and the unplaced-parts list group by device, not by the text.
3. Contactor (main contact + coil + auxiliary contacts), breaker with auxiliary contacts and push button with
   contact blocks share one device.

## Decisions

- A symbol moves to another device with `MoveToDevice`, not `place_function`: the move changes the reference,
  takes the part of the target and refuses a target without a free contact. The engine then assigns the function.
- Only devices with a symbol on a real sheet hold a tag. A device kept for its part after its symbols were deleted
  has no screen, so it must not block a tag.
- Renaming also updates footprints, PLC rows, mating references and study cases that name the device.
- The renumbering preview is computed by the engine (`renumber_plan`), the dialog only shows it.
- Push button symbols share a device only when one of them carries a contact configuration from its part;
  without it two equal references stay a reported duplicate, as the screen shows.
- Out of scope: aspects, electrical ratings, wire numbers, sheet operations.
