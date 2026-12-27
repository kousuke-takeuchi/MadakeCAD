# Protection checks (electrical model stage 6)

Spec: `docs/superpowers/specs/2026-12-25-electrical-model-design.md`, level 5 and the two report kinds.

## Scope and decisions

- Ratings only. No coordination, no trip curves, no short-circuit calculation. Stated in the assumptions.
- Project and single-sheet verification. A sheet checked alone cannot judge whether the project has protective earth.
- Topology is the alternating-current graph (`ac_calc`): wires, cable cores, contacts in any state, jumpers,
  label and cross-sheet joins. Sources, converters and transformers are boundaries.
- A zone is what stays connected when protective devices are removed. Upstream devices of a zone are the
  border devices whose far side reaches a supply terminal. A zone on a supply terminal (the 0 V or neutral
  side) is judged by the devices that feed the loads attached to it. See the spec's "As built" for the review changes.
- `elec.protection_exceeds_wire` (warning): one upstream device rated above the wire's ampacity. With several
  devices: an excess if the zone has no supply terminal and any rating is above; otherwise a pass only if the
  sum is within the ampacity, else not judged.
- `elec.fuse_rating`: extended in the DC check to breakers and other protective devices.
- `elec.breaking_capacity` (new code, error): breaking capacity below a source's short-circuit value. Only one
  of the two entered: not judged.
- `elec.voltage_class_mixed` (warning): AC and DC on one net. No voltage bands: the repository defines none.
- `elec.pe_missing` (warning): a PE pin without protective earth; an AC supply in a drawing with none.
- `elec.not_judged` is grouped: one finding per sheet and reason.

## Files

- `madake-base/src/protection.rs` (+ `protection_tests.rs`): topology use, judgements, `apply_to_report`.
- `madake-base/src/protection_report.rs`: load table and protection table rows and CSV.
- `ac_calc.rs`: expose the graph. `verify.rs`: rating check for breakers, DC load figures for the load table.
- `report_sheet.rs`: kinds `load-table`, `protection-table`. UI list, locales, CLI, MCP, Link API.
- Manual page, test cases, public docs (EN, JA), spec "as built".

## Steps (test first, one commit each)

1. Wire ampacity against the upstream device.
2. Breakers in the device rating check.
3. Breaking capacity.
4. Voltage class mix and protective earth.
5. Reports and their export paths.
6. Documents, `gen_spec.py`, full checks, before/after comparison of findings.
