# Device model stages 5 and 6: aspects and outside

Spec: `2026-12-25-device-model-design.md`. Screen: `design/opendesign/screens/36-device-aspects.html` (approved).
Format 44 (`device::DEVICE_ASPECTS_FORMAT`): prefix set, FreeCAD links of parts keyed by device id.

## Decisions

- `SymbolInstance.reference` stays the displayed tag: `K1` (plain) or `=A1+MP1-K1` (aspects). Every printed
  output therefore follows the project style without its own code. Text sent by clients is parsed back.
- Plain style with one reference in two locations: derived outputs that group by text (contact table,
  cross references, parts list, navigator, checks, simulation) read a view where those devices carry the
  full designation, so they are never merged.
- Prefix sets: MadakeCAD standard and the Japanese practice. The IEC 81346-2:2019 set is not built: the
  repository records only two of its letters and the screen asks for the standard's text first.
- A FreeCAD link of a part is keyed by device id; a symbol id is still accepted and mapped.

## Steps (each: failing test, code, commit)

1. `device.rs`: tag text and parsing, prefix sets, format 44 constant.
2. Engine: canonical reference, matching by aspects, numbering by product, `SetTagStyle`, character and
   duplicate refusals, distinct view for grouping.
3. FreeCAD links: migration 43 to 44 (fixture), command mapping, settling after edits.
4. DXF `TAG2`, KiCad `unit`.
5. Add-on: one row per device, old symbol-id links resolve.
6. Screen 36: property rows, multi selection, tag style dialog, ribbon entry, six locales.
7. Manual, test cases, docs (EN/JA), feature inventory section 11, spec "as built", `gen_spec.py`.
