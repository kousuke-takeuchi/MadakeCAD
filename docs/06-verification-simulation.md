# Verification & Simulation

[日本語](06-verification-simulation.ja.md)

Catch wiring mistakes before they leave the drawing office. MadakeCAD extracts a netlist from the drawing, runs electrical rules checks, and — uniquely — grounds its electrical judgments in a **real circuit solver (ngspice)** rather than heuristics alone.

## Available

### Netlist extraction
- Connectivity from coordinate coincidence (2.5 mm grid), junctions, and same-named net labels; terminal blocks contribute feed-through connections
- Deterministic net names (label name, or N001… sequence)

### ERC (electrical rules check)
- Unconnected pins (terminal blocks judged per terminal; one wired side counts), pins lying on a wire without a junction, dangling wire ends
- Empty and duplicate reference designators (relay coil/contact sharing is allowed), duplicate or conflicting wire numbers
- Conflicting net labels on one net (a classic short between potentials), relay contact counts against the part's contact configuration, mated connectors, cables and ports

### Electrical checks (ngspice-backed)
- The drawing is converted to a SPICE deck: wires become resistors (ρ·L/A, split at mid-wire connections), sources become voltage sources, loads with a known current become constant-current sinks (1 MΩ otherwise), switches, contacts and fuses become milliohm bridges. Terminal jumpers and the cores of run cables are included. Load current is read from the attribute or the value field, and run-cable cores are checked for ampacity
- Checks (`elec.*`): source reachability (`unreachable_load`), wire ampacity (`wire_ampacity`, `wire_unchecked`), voltage drop over the whole path, limit 3 % of supply (`voltage_drop`), fuse rating (`fuse_rating`), unreadable ratings (`unreadable_value`, an error; nothing is calculated from a guessed value, and only the circuits connected to that supply or converter fall back to the approximation), checks that could not be done (`not_judged`, for example a fuse without a rating), missing load current (`no_current_attr`), loads that draw no current in the solution (`load_not_energized`)
- **Contacts are treated as closed**, make contacts included, and both sides of a changeover contact are calculated; verification does not follow coils. A circuit that shorts the supply only when the contacts of two or more relays or contactors are closed together (forward/reverse) is split into combinations on the assumption that they are interlocked, and the assumption is reported as info; every such contact is closed in at least one combination. At most 16 combinations are calculated per changeover side; contacts left out are named in a warning. When the contacts have no reference, everything is calculated closed and reported as a warning (`exclusive_contacts`). Switches, push buttons, breakers and fuses always stay closed, so a short through them, or through a single relay, is reported as an overcurrent
- **Status and assumptions**: the report carries whether the circuit was solved, failed (`solve_failed`; the cause is `deck`, the circuit cannot be built, or `solver`), or not run (no source, or no ngspice: `approximate_mode`, graph approximation), and the list of assumptions. "Not evaluated" findings are never counted as a pass
- Results appear in a dockable panel with a status band; it says there are no problems only when the calculation is current and errors, warnings and not-evaluated findings are all zero. After an edit the band says the check has not been run. Also available via CLI (`madake verify`) and MCP (`run_verification`). `madake verify` prints the diagnostics and the calculation state, says no problems were found only when there are no errors, warnings or not-evaluated findings and the calculation neither failed nor lacked ngspice (it prints the number of not-evaluated findings instead), and prints `{diagnostics, solve, assumptions, checks, partial}` with `--json`
- The panel lists each finding with its sheet number and zone at the time of the check (errors, warnings, not evaluated, then info), can be narrowed to one sheet (findings about the whole drawing always stay), and reports how many kinds of drawing and electrical checks were run. When the circuit calculation fails, a row says that the electrical checks were not evaluated by it

### DC operating-point simulation
- Net voltages (min–max across each net, exposing wiring drop), component currents and power
- **Per-part result table**: each source, converter, fuse, load and part with a pin rating gets one row with voltage, current, the rating compared and the judgement; missing values read "None". A part is shown as within rating only when a rating was compared; otherwise it is "not evaluated" with the reason (no current value, no rating, not connected, open). A pin rating alone does not pass a fuse, supply or converter, and it is ignored on a load. Problems come first, then the parts that were not evaluated, then the rest; four or more parts with the same reason fold into one line with their number. A note says how many loads have an unknown current, because the other currents leave them out. Findings on wires and cables get their own rows. Study cases are chosen with chips in the panel header
- **Rest position and operated devices**: make contacts are open, break contacts closed and changeover contacts on the break side, as drawn. A device can be set operated or open: per study case (condition bar `操作 K1` / `開路 SW1`, or right-click a part; fuses and breakers can only be opened), or on the command line (`madake sim --operate PB1,K1`, `--open SW1`)
- **Contacts follow their coil**: a coil at or above its pick-up ratio (default 85 %) of its rated voltage (the coil voltage under Electrical ratings, otherwise the DC or unmarked voltage in the value field, otherwise the supply voltage) switches the contacts with the same reference; the calculation repeats until stable, at most the number of relays plus 2 passes (200 at most). A circuit that never settles (a coil cut by its own contact) reports `sim.contacts_unstable`. A coil that has voltage but less than it needs is named in a warning. Timer delays and hysteresis are not calculated; a manually operated device stays operated, with a warning when its coil has no voltage
- **Load current and ratings**: the attribute `current_a`, otherwise a current in the value field (`DC24V 20mA`), otherwise watts or VA divided by the DC voltage in the same value (`24V 5W`). Power without a voltage and the power of AC devices give no current. For a relay coil, amperes in the value are contact ratings and are not used; a lower-case `2a` is a contact count. Changing the value field to a part number that matches exactly one part in the parts database writes its rated current and contact configuration to the part
- **Simulation roles for any symbol**: a symbol definition may carry `sim` (`source`, `load`, `fuse`, `conductor`, `converter`, `none`, with the pins each role uses), so user symbols take part. Values come from the placed part's attributes: `voltage` / `r_int_ohm` / `i_max_a` (source), `current_a` / `v_min` (load), `rating_a` (fuse), `v_out` / `eta` / `i_out_a` / `i_limit_a` / `v_in_min` (DC/DC converter), `pin_rating_a` (current per pin). A converter needs a user symbol; none is bundled
- **Study cases**: named sets of conditions saved with the project (`Project.sim_cases`): value overrides, operated and open devices, shorts and broken wires. Right-click a wire for "Short here" / "Break here", or a part for "Short at pin N". Adding a condition while "Normal" is selected creates "Case N". CLI `madake sim --case NAME`, Link API / MCP `case_id`
- **Results on the drawing**: wires and parts are coloured by load (current ÷ limit): amber from 80 % to 100 %, red above 100 %. A status band shows calculated / could not calculate / not run since the last edit, with the assumptions behind a link, and the warnings (unknown reference, open contacts, port pins left out) are listed in the panel
- **Rating findings** (`sim.*`): fuse (`fuse_rating`), pin (`pin_rating`), source, converter, load terminal voltage, wire and cable-core ampacity (`wire_ampacity`), with `wire_unchecked` and `not_judged` (a fuse without a rating) shown as not evaluated and `unreadable_value` as an error
- CLI `madake sim` (`--operate`, `--open`, `--set REF.ATTR=VALUE`, `--short NET`, `--case`), MCP `simulate_op`. ngspice is located via `MADAKE_NGSPICE` → PATH → OS default paths (macOS/Linux/Windows)

### Limits
- DC operating point only: no AC, three-phase or transient analysis, no inrush or starting current; fuses and breakers are compared with their rated current only
- The simulation covers one sheet. Run-cable cores that land on port pins (multi-contact pins) are left out with a warning
- Ampacity values come from the table named "ビニル絶縁銅電線 60℃": PVC-insulated wire (60 °C), 30 °C ambient, a single run in air, 0.3 to 325 sq; insulation type, ambient temperature and bundling derating are not considered

## Planned

- Fuse selectivity/coordination across series fuses (after parts-DB SPICE models)
- Transient analysis (deferred until nonlinear/reactive SPICE models from the parts DB are in real use)
- ERC cross-check against `kicad-cli sch erc`
