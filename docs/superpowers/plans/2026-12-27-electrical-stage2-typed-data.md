# Electrical model stage 2: typed data

Spec: `docs/superpowers/specs/2026-12-25-electrical-model-design.md` ("Typed data"). Screen: `design/opendesign/screens/34-electrical-properties.html`.

## Goal

Ratings have typed quantities and units, show where each value comes from, and can be edited in a panel section. Nothing is guessed.

## Decisions

- One flat map `Ratings = BTreeMap<Field, RatingValue>` instead of one enum variant per role. A device has symbols of several roles, and the value source is per field.
- `Device.electrical` holds entered values only. Parts database values travel on the symbol as the `part_ratings` attribute, like `function_template`.
- Priority: simulation override, symbol attribute, device input, parts database, value field, default. Old writers keep working, also with the typed names (`rated_a`).
- `resolved_sheet` writes device and part values into attributes before a check runs. Checks do not change.
- Migration step 38 moves only attributes that are read without doubt. The value field stays where it is.
- AC is never calculated as DC. An AC source makes its circuit unevaluated.
- Pick-up voltage: 85 % of the coil voltage by default, `pickup_ratio` per coil. Drop-out voltage is not offered until stage 3 uses it.
- `SetElectricalSettings` stores the ampacity table id (one table), reduction factor, voltage drop limit and default source voltage. No new values.

## Tasks

1. Core: `electrical.rs` (types, parsing, resolution, view, migration), commands, settings, checks. Tests in `electrical_tests.rs`.
2. Parts database schema 9 with a `ratings` column and the usual backup.
3. Queries for the panel: Tauri command and Link API route, documented in both languages.
4. `ElectricalSection.vue`, part picker and part number change, locales, Vitest.
5. Documents: spec "as built" notes, data model, manual page, manual test cases, feature inventory, `gen_spec.py`.
