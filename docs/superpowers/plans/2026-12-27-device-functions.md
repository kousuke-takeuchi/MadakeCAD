# Functions and terminals (stage 3 of the device model)

Spec: `docs/superpowers/specs/2026-12-25-device-model-design.md`.

## Rules

1. Functions exist for relay coils, relay contacts (NO, NC, changeover) and the 3 pole contactor main contact.
2. Template source, first match: manual functions of the device; the `function_template` attribute copied from the
   part (parts database column `functions`); `contact_config`; none.
3. Without a template nothing changes: pins print the symbol pin, the contact map keeps the reading order numbers.
   No number is generated for it (differs from decision 7 of the spec, on purpose: an electrician wires from it).
4. A template from `contact_config` keeps the arrangement that the contact map showed when it was first made
   (placed contacts in reading order, then NO, NC, changeover). A coil alone gives NO, NC, changeover.
5. A symbol keeps its function key. New, pasted or moved-in symbols take the first free function of their kind;
   NO and NC may take a free changeover pole. Comparison sheets are assigned apart and take no pole.
6. More contacts than the part has: no function, no number, a diagnostic.
7. One resolver (`device_function.rs`) through `PinLabels`: reports, contact map, device tree, DXF, KiCad,
   netlist output, MCP pins, messages. The webview computes the same from `Project.devices`.
8. Format 37 (changed in review; the first version kept 36). The step assigns the functions, keeps the old file as
   `.v36.mdkproj.bak` and reports the relays whose printed numbers changed.
9. Numbers from `contact_config` are marked `generated` and listed by `device.generated_terminals` (info).
10. The parts database is copied to `parts.v<old>.sqlite.bak` before its update, which is one transaction.

## Commands

`SetDeviceFunctions { id, functions }` (manual functions; empty returns to derived ones) and
`PlaceFunction { sheet_id, entity_id, function }` (`null` releases). Link API only; no screen.

## Not in this stage

Numbers beside contact symbols on the drawing, moving a contact in the interface (design waits for approval),
other device kinds (stage 4), DXF `TAG2` and KiCad `unit` (stage 6).
