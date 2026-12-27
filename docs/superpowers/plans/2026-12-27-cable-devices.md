# Cables as devices (connection model stage 6)

Spec: `../specs/2026-12-25-connection-model-design.md` section 4, stage 6. File format 43.

## Decisions

- `Cable.device` links a drawing to a device of kind `cable`. `Device.content` holds core count, size,
  length, shield and the core table; the part number is the device's first part.
- The drawing keeps its own geometry and core assignments (`wire`, `end_a`, `end_b`). Its reference, part
  number, core count, size, length, shield and core colour/size are views of the device, written to the
  file like a symbol reference.
- Drawings are one cable only when reference, part number, core count, size, length and shield agree, no core
  name is used by both, and the union fits the core count. Otherwise they stay separate devices with the same
  reference and verification reports a core used twice.
- The core table is the union of the drawn cores until `set_cable_cores` (or a cable part) defines it.
- The drain is a core named by `shield.drain_core`. It does not count against the core count and may land
  on one end only. Existing shields get no drain core.
- A run end may be a pin on another sheet. `CoreEnd` keeps its shape, so connection data keys are unchanged.
- Parts database schema 11: `cable_cores` (user data, no bundled samples).

## Steps (each test first)

1. `cable_content.rs`, `Cable.device`, `CableCore.sq`, `CableShield.drain_core`.
2. `cable_device.rs`: join rule, migration (fixture `before-cable-devices.mdkproj`), notes.
3. Engine: settle after each edit, `set_cable_cores`, `assign_core`, `AddCable` core numbering.
4. Netlist and connection table: run ends on other sheets.
5. Reports, verification, per-part core size.
6. Parts database, MCP `connect_cable`, docs (EN/JA).
7. Frontend: keep the dialogs working, core selection (screen 35), project-wide cable numbers.
8. Randomized command test, comparison with the base commit, manual page and test case.
