# Electrical model (design)

Date: 2026-12-25. Status: approved on 2026-12-27, implementation in progress by stage (see `2026-12-25-redesign-order.md`).
Redesign candidate R4 of the full review of 2026-12-25. Review items covered: R4, D10, D11, D12, and the
simulation side of D2 and D7. Read `2026-12-25-redesign-order.md` first.

Path shorthand: `core/` = `src-tauri/crates/madake-core/src/`, `mcp/` = `src-tauri/crates/madake-mcp/src/`,
`cli/` = `src-tauri/crates/madake-cli/src/`. Line numbers are those of commit `73ceb2e`. Sources `[S1]`... are
at the end. Examples are invented.

## Problem

Electrical values are text, the circuit that is calculated is one sheet with a battery, and a failed calculation
looks like a pass.

- **D12, values as text.** Every electrical value is a string attribute read by one function that returns the
  first run of digits and ignores the rest (`core/verify.rs:363-371`); it is reused by the deck builder and the
  simulation (`core/spice.rs:117-128`, `:193`, `core/sim.rs:338`, `:427`). By that code `"500mA"` reads as 500
  and `"3P 20A"` as 3. There is no unit or prefix handling anywhere in the core (search for unit parsing finds
  only this function). Units exist only as name suffixes (`current_a`, `rating_a`, `r_int_ohm`, `length_m`).
- **Ratings on parts.** A part has a rated voltage as free text and a rated current as a number
  (`core/parts.rs:44-49`); no power, breaking capacity, trip curve, coil voltage, frequency or phase count
  (`core/parts.rs:31-90`). The rated current is copied into the attribute that the verification reads as the
  **load** current (`src/components/SymbolPickerDialog.vue:184`, `core/verify.rs:430`), so one number means two
  things. `spice_model` is stored and never read (`core/parts.rs:68-70`).
- **D11, ampacity.** One table of six sizes up to 3.5 sq, described in the code as customary values of one wire
  family; a size above the table takes the last value, 33 A (`core/verify.rs:343-361`). The simulation instead
  declines to judge such a wire (`core/sim.rs:525-540`). No insulation type, ambient temperature or bundling
  input exists.
- **D10, failures.** The verification's simulation helper returns "no result" for three different causes
  (deck error, solver not found, solver failed) and the verification falls back to an approximation with one
  message that always says the solver was not found, and only when the sheet has a battery
  (`core/verify.rs:328-334`, `:596-603`). The solver run checks only the exit status and accepts an empty
  result (`core/ngspice.rs:99-125`, parser `:79-96`); a missing node reads as 0 V (`core/verify.rs:319-325`,
  `core/sim.rs:231-237`).
- **R4, sources and scope.** The deck is built for one sheet (`core/spice.rs:132`, `:186-190`). Among the
  bundled symbols only `battery` is a source: every bundled symbol has no simulation role
  (`core/symbol.rs:323`), and the deck takes `battery` by id (`core/spice.rs:232-233`); `ac_source`,
  `transformer`, `rectifier_bridge` and `power_rail` produce nothing. Only a DC operating point is run
  (`core/ngspice.rs:99-125`). The source role is documented as DC (`core/symbol.rs:53`).
- **Contacts.** All switches and contacts are closed in the verification (`core/verify.rs:373-376`). In a
  simulation a device is opened by reference, which opens its make and break contacts alike and leaves the coil
  as a load (`core/spice.rs:428`, `:536-554`). A coil does not operate its contacts.
- **Voltage drop.** Judged per wire against 3 % of the source voltage, only for wires with a length
  (`core/verify.rs:521-560`, `:642-656`, constant `:339`). It is not accumulated from the source to the load.
- Jumpers and cable cores do not conduct in the deck (`core/spice.rs:242-253`; connection spec).
- The solver runs while the document lock is held (`mcp/lib.rs:2260`, `mcp/link_api.rs:699`), so edits wait for
  it. (This follows from the lock scope in the code; it was not measured.)

## How established tools handle it

- **Sizing tools do the calculation from product data.** A calculation tool for
  low-voltage installations sizes cables and protective devices, checks cascading and selectivity, and relies on
  a multi-manufacturer catalogue [S1]. A protection coordination tool works on time-current curves from a
  verified device library [S2]. A manufacturer's planning tool dimensions a network with short-circuit
  calculation based on real products, and a companion shows tripping characteristics with tolerance bands [S3].
  One vendor describes sizing in a calculation tool and exporting the result to the schematic tool [S4]. The
  point for this spec: **judging protection coordination needs manufacturer curve data**, which a drawing does
  not have.
- **Sizing rules.** IEC 60204-1 (as read from a public copy of the 2006 EN text, see Sources) makes current-carrying capacity depend on insulation, number of loaded
  conductors, installation method, grouping and ambient temperature, gives a table for PVC copper conductors at
  40 °C by installation method, and limits the voltage drop from the supply point to the load to 5 % [S5]. In
  Japan the allowable currents of insulated wire are tabulated by size (for example 2 mm² 27 A, 3.5 mm² 37 A,
  5.5 mm² 49 A, 8 mm² 61 A, 14 mm² 88 A, 22 mm² 115 A at 30 °C, with reduction factors for wires in conduit)
  [S6]; the interior wiring code limits the drop to 2 % each for feeder and branch as a principle, with larger
  totals for long runs [S7]; the simplified formula is `e = K · L · I / (1000 · A)` with K = 35.6 for
  single-phase two-wire, 30.8 for three-phase three-wire and 17.8 for line to neutral [S7][S8].
- **Numbers with units.** ngspice reads scale suffixes and ignores other letters after a number, and `M` means
  milli while mega is `Meg` [S9]. KiCad accepts prefixed values in its own fields, where `M` is mega, and passes
  raw SPICE text unchanged to ngspice, so the two layers use different conventions [S10]. Component data
  dictionaries define each property with a unit (IEC 61360, ECLASS) [S11].

## Proposed model

### 1. Quantities

```
Quantity { value: f64, unit: Unit }           // stored in base units: V, A, Ω, W, VA, Hz, m, mm², s, °C
parse_quantity(text, expected: Unit) -> Result<Quantity, QuantityError>
```

- Accepted text: a number, an optional SI prefix (`p n µ u m k M G`, case-sensitive, `M` = mega as in KiCad's
  own fields [S10]), an optional unit that must match the expected one (`A`, `V`, `Ω`/`ohm`/`R`, `W`, `VA`,
  `Hz`, `m`, `sq`/`mm2`). `500mA` is 0.5 A. `3P 20A`, `2.5-4A` and a bare `DC24V` are errors, not guesses;
  `DC 24 V` belongs in typed fields (below).
- A value that cannot be read is the diagnostic `elec.unreadable_value` on that device and the check that needs
  it is reported as not done. Nothing is replaced by a default silently.
- The deck writer prints plain numbers in base units with an exponent, never a suffix, which avoids the `M`
  ambiguity of [S9].
- In the file a quantity is a JSON number in the base unit with the unit in the field name
  (`rated_current_a: 0.5`), which is the convention the file already uses (`length_m`). Text entry and display
  use `parse_quantity` and a formatter.

### 2. Typed electrical data

On the device (device model spec), replacing free attributes:

```
Device.electrical: Option<Electrical>
Electrical =
  | Source    { system: Dc | Ac1 | Ac3, nominal_v, frequency_hz?, r_int_ohm?, i_max_a?, short_circuit_ka? }
  | Load      { system, rated_v, rated_a? | rated_w? + power_factor?, v_min?, duty: Continuous | Intermittent }
  | Protective{ kind: Fuse | Mccb | Mcb | Elcb | Thermal, rated_a, poles, breaking_ka?, curve: Option<String> }
  | Switching { rated_a?, coil: Option<Coil> }        // relays, contactors, switches
  | Converter { v_in_min?, v_in_max?, v_out, i_out_a?, i_limit_a?, eta? }   // power supplies, DC-DC
  | Transformer { primary_v, secondary_v, rated_va, impedance_pct? }
  | Passive   { resistance_ohm? }
Coil { rated_v, system, pickup_ratio: f64 (default 0.85), dropout_ratio: f64 (default 0.1), rated_a? }
```

- Which pins play which role comes from the symbol definition's simulation role, as today
  (`core/symbol.rs:50-84`). The bundled power symbols get roles: `battery` and `power_rail` are DC sources,
  `ac_source` an AC source, `transformer` a transformer, `rectifier_bridge` a converter. A three-phase supply
  symbol (L1, L2, L3, N, PE) is added.
- Rated current and load current are separate fields. The parts database gets typed rating columns (a JSON
  column `ratings` matching `Electrical`, parts schema step), and placing a part copies them into the device.
  `rated_voltage` text and `rated_current_a` (`core/parts.rs:44-49`) are read once into the new column where
  `parse_quantity` accepts them.
- Wires: `sq` and length are numbers today (`core/model.rs:1304-1310`) and stay. Insulation class and
  installation condition are project settings (below), not per wire, in the first version.
- Nets: the potential definition of the wire number spec gives kind (`Dc` or `Ac`) and nominal voltage per net.
  Whether an AC net is single-phase or three-phase (`Ac1` / `Ac3`) comes from the source device, not from the
  potential; kinds `Pe`, `Signal` and `Unknown` give no system.

### 3. Result state

```
Analysis { status: NotRun | Ok | Failed { reason } | Partial { missing: Vec<String> }, engine: Solver | Approximation, ... }
```

- The three failure causes are kept apart (`deck`, `solver_not_found`, `solver_failed`), each with its message.
- A solver answer without a value for a node of the deck is `Partial`, and every finding that would need that
  node is "not judged", never 0 V.
- The verification shows the analysis status as its own line, with severity warning for `Failed` and `Partial`.
  A project with no source has status `NotRun` with the reason, not silence.
- The interface, MCP, Link API and CLI show the status first (`core/sim.rs:137-148` gains the field).

### 4. Scope of calculation

In scope, in this order:

| Level | What | How |
|---|---|---|
| 1 | DC operating point of the whole project | Deck from the connection table (one resistor per connection), sources and loads from typed data, solver as today |
| 2 | Accumulated voltage drop, source to each load | From the level 1 node voltages: `(V_source − V_load) / V_nominal` per load, against a project limit |
| 3 | Contact states | A state per switching device and study case; optional coil coupling by iteration (below) |
| 4 | AC single-phase and balanced three-phase, steady state, by formula | Load currents from ratings; drop by `e = K·L·I/(1000·A)` [S7][S8] along the connection path; no solver |
| 5 | Protection checks on ratings | Wire ampacity ≥ rating of the nearest upstream protective device; device rating ≥ load current; breaking capacity ≥ source short-circuit value when both are given; voltage class mix on one net; PE present |

- **Level 1** replaces the per-sheet deck (`core/spice.rs:132`). Ground is the negative pole of the first DC
  source in device order, as today (`core/spice.rs:259-266`). Several isolated DC systems are solved as separate
  decks, one per connected group, instead of tying them with 1 mΩ (`core/spice.rs:577-630`).
- **Level 2** replaces the per-wire 3 % test (`core/verify.rs:547`). The limit is a project setting with presets
  taken from the sources: 5 % ([S5]) and 2 % feeder + 2 % branch ([S7]).
- **Level 3.** `SimCase` (`core/model.rs:180-194`) gets `states: BTreeMap<DeviceId, SwitchState>` with
  `Operated | Released | ForcedOpen`; an operated device closes its make contacts and opens its break contacts,
  using the function kinds of the device model (device stage 3). `ForcedOpen` opens every contact of the device,
  which is what `open_switches` means today (`core/spice.rs:428`, `:536-539`); `open_switches` is migrated to it. Coil coupling: solve, set each relay to
  operated when its coil voltage is at or above pickup, released at or below dropout, solve again, at most 20
  rounds; a state that does not settle is reported as `sim.sequence_unstable` with the devices involved. Timers
  and latching behaviour are out of scope.
- **Level 4** is arithmetic, not simulation. Three-phase is treated as balanced. A net whose potential is AC is
  left out of the DC deck and handled here; a converter or transformer is the boundary between the two.
- **Level 5** checks ratings only. The ampacity table is chosen per project from named tables, each with its
  source and conditions in the data: the machine wiring table of [S5] by installation method, and the Japanese
  insulated wire table of [S6] with a reduction factor field. Sizes above the chosen table are "not judged"
  (the behaviour of `core/sim.rs:525-540`), never clamped. Today's table (`core/verify.rs:343-350`) stays
  available under its own name for existing projects. Table values are entered from the purchased standards at
  implementation time and reviewed by the user; the public copies cited here are for orientation only.

Out of scope, with the reason:

- **Selectivity and time-current coordination.** Needs manufacturer curves and tolerance bands, which the tools
  that do this take from product libraries [S1][S2][S3]. The `curve` field only stores a label. Showing
  user-entered curves side by side (the planned "time-current curves" sub-project named in
  `docs/superpowers/specs/2026-11-17-sim-cases-design.md:4-5`) is display, not judgement, and stays a separate
  small spec.
- **Short-circuit current calculation.** Needs source and transformer impedances and a standard method; only a
  given value at the source is compared with breaking capacity (level 5).
- **Transients**: inrush, motor starting, timing, switching sequences over time. Only the operating point
  exists today (`core/ngspice.rs:99-125`), and a transient needs device models the parts data does not have.
- **Unbalanced three-phase, harmonics, power factor correction, neutral current.**
- **Thermal derating beyond one reduction factor per project**; cable grouping and installation method per
  route belong to a sizing tool [S1].
- **AC by circuit solver.** Possible in principle, but it needs complex impedances for every load; the formula
  of level 4 matches how such drops are estimated in practice [S7][S8].

### 5. Running

The solver runs on a copy of the data it needs, outside the document lock, and the result carries the document
revision it was computed for; a result for an older revision is shown as stale. The mechanism (copy, release,
revision tag) is stage 6 of the engine spec; stage 3 of this spec uses it and does not build its own.

## File format and migration

Prerequisites: migration chain (engine spec) for stages 2 and later; device table (device model stage 1) for
typed data; for stage 3 the connection table (connection spec stage 2), the function kinds of device stage 3
and the lock-free calculation of engine stage 6; for stage 4 the potentials of wire number stage 5.

One `format_version` step per stage that changes the file; numbers assigned at merge time.

- Stage 2 also stores the project's electrical settings (ampacity table, limits); additive, defaults equal to
  stage 1's fixed values.
- Stage 2 migration "typed electrical data": for each device, read `SymbolInstance.value` where today's code
  takes an electrical value from it (source voltage `core/verify.rs:423`, `core/spice.rs:257`; fuse rating
  `core/verify.rs:577`, `core/sim.rs:383`; converter output `core/spice.rs:485`) and the attributes that are used today
  (`voltage`, `current_a`, `rating_a`, `pin_rating_a`, `i_max_a`, `i_out_a`, `i_limit_a`, `r_int_ohm`, `v_out`,
  `eta`, `v_min`, `v_in_min`; `core/spice.rs:256-258`, `:451`, `:466`, `:485-500`, `core/sim.rs:383-501`) with
  `parse_quantity`. For `value` only, the migration has its own legacy reader: a leading `DC` or `AC` followed
  by a quantity in volts (`DC24V`) is split into `system` and `nominal_v`; this reader is not used for new input.
  A value that parses moves into `Device.electrical`; a value that does not stays as an
  attribute and gets `elec.unreadable_value`. **A value that today reads differently from what it says (the
  `500mA` case) changes its meaning in this step**; the migration writes a list of such devices into
  `migration_notes` (engine spec, section 5) so the user can review them.
- Stage 3 migration "switch states": `SimCase.open_switches` becomes `states` with `ForcedOpen` for each named
  device, keyed by device id, so migrated cases give the same result. `overrides` keep working on attribute names for one release and map to typed fields.

## Commands

All through `Engine::execute`, each with an inverse (the previous value).

- `SetDeviceElectrical { device, electrical }`.
- `SetElectricalSettings { settings }`: ampacity table name, reduction factor, voltage drop limits, default
  nominal voltage (today a constant, `core/verify.rs:341`).
- `SetSimCase` (`core/command.rs:142-149`) carries `states`.

Running an analysis is not a command; it changes nothing in the document.

## Effects

- **Netlist / connections**: read only. The deck uses connections, so jumpers and cores conduct.
- **Reports**: a load table (device, system, rated and calculated current, voltage at the load, drop %) and a
  protection table (device, rating, protected wires, smallest ampacity) as new report kinds.
- **Verification**: `elec.*` codes keep their names where the meaning is the same (`elec.wire_ampacity`,
  `elec.fuse_rating`, `elec.voltage_drop`, `elec.unreachable_load`; `core/verify.rs:436-682`);
  `elec.approximate_mode` is replaced by the analysis status; new: `elec.unreadable_value`,
  `elec.not_judged`, `elec.protection_exceeds_wire`, `elec.voltage_class_mixed`, `elec.pe_missing`,
  `sim.sequence_unstable`. The approximation path (`core/verify.rs:607-619`) stays as the engine when the
  solver is missing, and says so in the status.
- **Simulation overlay** (`core/sim.rs:122-135`): unchanged shape, plus the status.
- **MCP / Link API / CLI**: `simulate_op` (`mcp/lib.rs:2252-2276`), `POST /api/v1/simulate/op`
  (`mcp/link_api.rs:695-710`) and `madake sim` (`cli/cli.rs:55-70`) default to the project and accept
  `sheet_id` as a filter of what is shown; results start with `status`. `madake sim --set M1.current_a=40`
  accepts quantities (`--set M1.rated_a=500mA`). `madake verify` prints the status line.
- **FreeCAD add-on**: lengths come back per connection (connection spec); nothing else.
- **KiCad / DXF**: electrical data is not exported or imported today beyond attributes; unchanged.
- **Parts database**: typed `ratings`; the picker copies ratings into the device and no longer writes
  `current_a` from the rated current (`src/components/SymbolPickerDialog.vue:184`).

## Staged rollout

1. **Honest results.** `parse_quantity`, `elec.unreadable_value`, analysis status with the three failure
   causes, missing nodes not read as 0 V, sizes above the table "not judged", the ampacity table named in the
   result (one fixed default table; choosing a table per project is stage 2). Works on
   today's attributes and per-sheet deck. Closes D10, D11, D12. No file change.
2. **Typed data.** `Device.electrical`, parts `ratings`, `SetElectricalSettings` and the stored settings,
   migration with the review list, the "Electrical"
   section of the properties panel (designed first, per the project's design workflow; this is sub-project 3 of the simulation
   work named in `2026-11-17-sim-cases-design.md:4-5`).

   As built (2026-12-27):
   - `Device.electrical` is one flat map from a typed field to a value, not one enum variant per role, because a
     device has symbols of several roles and the value source is per field. It holds entered values only.
   - Parts database values travel on the symbol as the `part_ratings` attribute. Parts schema 9 adds `ratings`;
     when empty it is derived from `rated_voltage` and `rated_current_a` on read.
   - Priority: simulation override, symbol attribute, entered value, part value, value field, default. Older
     writers (Link API, MCP, CLI `--set`, study cases, templates, macros) keep working unchanged.
   - The value field is not copied into typed data, so later edits of it still take effect.
   - Pick-up default 85 % is the program's choice and is not checked against a standard. Drop-out is left to
     stage 3.
   - A part number change never removes an entered value. Older files do not record whether a rated current came
     from the parts database, so migration keeps it as entered and names the parts in the conversion notes. When
     the part number changes, the app logs the kept entries that differ from the new part.
   - A symbol that gets another tag takes the entered values of its own role to the new device. It never
     overwrites a value of a device that already exists.
   - `ratings` of a registered part are validated with the same reader as the panel.
   - `SetElectricalSettings` has no screen yet. The only ampacity table is today's.
   - File format 38. AC sources are not calculated.
3. **Project-wide DC and contact states.** Deck from connections, accumulated drop, switch states and coil
   coupling, solver outside the lock.

   As built (2026-12-27):
   - All schematic sheets are placed apart on one merged sheet (the same one verification uses) and solved once.
     A sheet id only filters the result. Tidy-variant sheets are solved alone.
   - Nets are joined as in the project netlist. Mated connectors do not conduct yet.
   - Accumulated drop and the solver outside the lock were already in place.
   - Coil coupling stays always on, as it already shipped, and keeps its limit of relays plus 2 (200 at most).
     The finding code stays `sim.contacts_unstable`.
   - Drop-out is `dropout_ratio`, default 10 % as in this document, not checked against a standard.
   - Study cases keep `open_switches` and `operated`; no state field and no file format change.
   - An alternating supply is left out and reported, except a battery or source-role part on the chosen sheet,
     which stops the calculation. Loads on it are "not judged"; contacts of relays on it stay as drawn. A converter
     fed from it by a closed path keeps its DC output. An unreadable DC supply anywhere still stops the calculation.
   - A load that no calculated source reaches, even with all contacts closed, is "not judged", never 0 V.
     Nets, wires and pins without such a path have no value (`null`); the return side of a fed source is 0 V.
   - Isolated DC systems stay in one deck. Each negative is tied to ground; the tie never closes a loop, so it
     carries no current.
4. **Other sources.** Roles on the bundled power symbols, three-phase supply symbol, potentials on nets,
   separate decks per DC system.

   As built (2026-12-27):
   - A bundled `ac3_source` symbol (L1, L2, L3, N, PE). Its look (a box with `3~`) is not from an approved design.
   - The roles of the bundled power symbols are read in one function (`potential::terminals`), not from
     `SymbolDef.sim`: a simulation role on `battery` would change DC results. `power_rail` is not a source of the
     deck; it carries the potential entered on it.
   - A potential is `PotentialDef { kind, nominal_v, pole }`, stored as the JSON attribute `potential` on a net
     label or net mark (no file format step). `SetPotential` writes it. Net potentials come from entered values,
     supply terminals and followed contact and protective devices. Nothing is guessed from a net name.
   - `potential.conflict` is reported for contradicting entered or supply potentials, two poles of one source on
     one net, entered voltages that do not match the source, and reversed parallel DC sources. Two-terminal
     sources of different entered voltage in direct parallel are a warning with the same code.
   - When only the positive net of a DC source has an entered voltage, its negative net counts as 0 V. With
     several DC sources this is checked only when the source voltage is the higher one, because the source may be
     one of a series.
   - Not a conflict: N and PE of one source, a 0 V and an AC neutral on a net with a protective earth, an earthed
     output of an AC converter (its neutral side is not known), an entered L beside a phase.
   - Conflicts are judged on nets only. A potential followed through a contact, fuse or breaker is listed and not
     compared, and it does not pass a mated connector.
   - DC systems stay in one deck. A separate deck gives the same numbers for isolated systems. What the user
     needs is the exclusion per circuit: an unreadable supply leaves out only its own circuit (a shared 0 V wire
     has no value). With no other usable supply the calculation stops as before.
   - All AC sources are left out, also on the shown sheet, and reach through transformers and rectifiers.
     When every source is AC, verification is `NotRun` with the names of the sources as the reason, and each load
     is "not judged"; the approximation is not used. The simulation is refused with the same names.
   - A converter with `v_in_min` whose input reaches no supply has no output value.
   - An AC coil is not operated by DC. It is AC when `coil_system` or `coil_v` says so, or the value text has an
     AC voltage and no current (with a current the text is read as the contact rating). Ranges (`AC100-240V`),
     `交流100V` and `AC200` without a unit count as AC; a lower-case `a` is a number of contacts, and a current
     under 0.1 A is read as the coil current. Both limits are the program's choice.
5. **AC by formula.** Level 4.
   As built (`ac_calc.rs`), where the text above left a point open:
   - Current from power is the definition of AC power, `P / (V·pf)` and `P / (√3·V·pf)`, with entered `pf`
     only. `Load` has no efficiency, so a motor with `rated_w` alone is not judged.
   - `K = 17.8` per conductor for every two-wire circuit (35.6 for equal conductors); `30.8` times the longest
     phase path for a three-phase load. A line-to-neutral voltage is `V / √3`.
   - Currents add arithmetically. A three-phase load on a conductor that also feeds single-phase loads, and a
     load whose neutral carries two phases, have no drop (not judged).
   - A transformer primary takes the reflected load current `I2·secondary_v / primary_v`, without the exciting
     current. A limit that only `rated_va / primary_v` would exceed is not judged: calling it an excess is false for
     a lightly loaded transformer, and passing it hides that the transformer may draw its rated current.
   - The neutral of loads on several phases is not judged for wires, protective devices and contacts.
   - Verification closes every contact and switch, both sides of a changeover contact in turn, and splits contactors
     that would short the supply into states with the same search as the DC part; the largest current counts.
     Simulation uses the drawn and operated state. AC coils do not operate contacts by themselves.
   - A supply with any load that cannot be judged reports excesses only, never a ratio or drop within the limit. A
     connector counts as such a load. Without any calculated AC load the status is `NotRun`.
   - `rated_v` must equal the circuit voltage (to the whole volt), be one of several listed values or a range that
     contains it. Otherwise the current is not calculated from power; an entered rated current is still used, and the
     difference is reported as not judged.
6. **Protection checks.** Level 5 and the two report kinds.
   As built (2026-12-27, `protection.rs`, `protection_report.rs`), where the text above left a point open:
   - Ratings only. Disconnectors and a supply's output current limit are not protective devices.
   - A zone is what stays connected when protective devices are removed (contacts in any state count as
     connected). Zones on the return side (0 V, neutral), also behind a pole of a main breaker, are judged by the
     devices feeding their loads. A device in the return never protects the line side.
   - Wires that cannot be compared are `elec.not_judged`, one entry per sheet and reason with the wire count: the
     lead from a source to the first device, a drawing or circuit without a device, wires fed through a part
     (PLC output), a return shared with a connector whose far side is not in the drawing's connections.
   - Poles of one device in parallel count with the sum of their ratings.
   - Several devices: an excess when any of them alone exceeds the ampacity of a wire they feed directly;
     otherwise a pass only when the sum fits, else `elec.not_judged`.
   - `elec.breaking_capacity` is a new code (the text above named none). Several sources are not added up.
     Transformer and converter outputs have no short-circuit field, so they are not judged.
     Thermal relays are left out. A source that shares only the return with a device does not feed it.
   - `elec.voltage_class_mixed` compares AC with DC only; no voltage bands are defined.
   - `elec.pe_missing`: a pin named or numbered `PE` without protective earth, or an AC supply in a project with
     no protective earth. Parts without a PE pin are not judged.
   - Reports `load-table` and `protection-table`, CSV and framed pages. Each judgement column names what it judges
     (wires, breaking capacity, voltage drop); the load current of a device is judged by the verification only.

## Test plan

- Quantities: each prefix and unit; `500mA`, `0.5 A`, `1.5kW`, `24V`; rejection of `3P 20A`, `2.5-4A`, a wrong
  unit, an empty text; round trip through the formatter.
- Status: solver missing, deck error, solver failure and an answer without a node each give their own status
  and no finding claims a pass; a project without a source is `NotRun`.
- Ampacity: each named table at its first and last size; a size above the table is "not judged"; 14 sq with
  60 A is not an error under the Japanese table (D11).
- Migration: readable attributes move; unreadable ones stay and are listed; the `500mA` device is in the review
  list.
- Project deck: a load on sheet 2 fed from a source on sheet 1 through a label, through a jumper, through a
  cable core; two isolated DC systems give two results.
- Accumulated drop: three wires in series, each under the limit, together over it.
- States: an operated relay closes its make contact and opens its break contact; coil coupling settles for a
  self-holding circuit; an oscillating pair is reported.
- AC: single-phase and three-phase drop against hand-calculated values with the formula of [S8].
- Protection: wire smaller than its breaker; breaker smaller than its load; mixed voltage classes on one net.
- Entry points: Link API, MCP, CLI show the status and accept quantities.

## Decisions for the user

Decided on 2026-12-27: the user approved the redesign; every recommendation below is adopted. Exception, decision 4: the values of table (a) must be copied from purchased standards that are not available here, so (c), today's table, stays the default for all projects. The project setting that selects a table is still built, and (a) is added when its values are supplied. No value may be guessed.

1. **How far the calculation goes.** (a) Levels 1 to 5 as above, coordination and short-circuit calculation out
   (proposed). (b) Stop at level 3 and leave AC and protection to an external sizing tool. (c) Add
   time-current coordination. Recommendation: (a). (c) needs curve data per product that this project cannot
   maintain; (b) leaves the common "wire smaller than its breaker" mistake undetected.
2. **AC method.** (a) Formula on ratings (proposed). (b) AC analysis in the solver. Recommendation: (a).
3. **Unreadable values.** (a) Error and "not judged" (proposed). (b) Keep guessing the leading number with a
   warning. Recommendation: (a); a wrong pass is worse than a missing one.
4. **Default ampacity table for new projects.** (a) The Japanese insulated wire table with a reduction factor
   the user sets [S6]. (b) The machine wiring table [S5]. (c) Today's table. Recommendation: (a) for projects in
   Japanese, with existing projects kept on (c) until the user switches. The values must be entered from the
   purchased documents.
5. **Voltage drop limit preset.** (a) 5 % from supply to load [S5] (proposed for control panels). (b) 2 % + 2 %
   [S7]. Recommendation: (a) as default, (b) selectable.
6. **Coil coupling.** (a) Optional per study case, off by default (proposed). (b) Always on. Recommendation:
   (a); with (b) every drawing whose coils lack ratings would show unsettled states.
7. **Migration of values whose reading changes.** (a) Migrate by the new parser and list every change
   (proposed). (b) Keep the old number as the value. Recommendation: (a); (b) writes the old misreading into
   typed data.

## Sources

- [S1] ETAP, "Caneco BT | LV Electrical Calculation and Sizing Software": https://etap.com/product/caneco-bt
- [S2] ETAP, "Protection & Coordination | Selectivity Analysis":
  https://etap.com/product/overcurrent-protection-selectivity
- [S3] Siemens, "SIMARIS Planning Tools": https://www.siemens.com/en-us/products/simaris/
- [S4] Trace Software, "elec calc and Electric P8 d'EPLAN: A powerful combination for electrical design":
  https://www.trace-software.com/en/elec-calc-and-electric-p8-deplan-a-powerful-combination-for-electrical-design/
- [S5] Public national copy of EN 60204-1 (2006 edition text), conductors and voltage drop:
  https://dnaop.com/html/61446_10.html . Values must be checked against the purchased standard.
- [S6] Panasonic, "電線・ケーブルの種類と特性" (reproduces 内線規程 tables 1340-1 and 1340-2):
  https://www2.panasonic.biz/jp/basics/electric/electricity/cable-type/
- [S7] 共同カイテック, "バスダクトの設計サポート" (excerpt of the 内線規程 voltage drop rule and coefficients):
  https://www.ky-tec.co.jp/support/figure.html
- [S8] ハタヤリミテッド, "電圧降下について": https://www.hataya.jp/uploads/post/179/2_1.pdf
- [S9] "Ngspice User's Manual", number fields:
  https://ngspice.sourceforge.io/docs/ngspice-html-manual/manual.xhtml
- [S10] KiCad 9.0 documentation, "Schematic Editor", value notation and simulation:
  https://docs.kicad.org/9.0/en/eeschema/eeschema.html
- [S11] Wikipedia, "IEC 61360": https://en.wikipedia.org/wiki/IEC_61360 ; "ECLASS":
  https://en.wikipedia.org/wiki/ECLASS

Not confirmed from a public page, and therefore not relied on: whether EPLAN Electric P8 itself calculates
voltage drop; the figures of IEC 60364-5-52 Annex G; whether the Japanese ampacity table is also in the
interpretation of the technical standard (article number not verified); the content of JCS 0168; the inputs of
Schneider Ecodial.
