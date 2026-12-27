# Physical connection model (design)

Date: 2026-12-25. Status: approved on 2026-12-27, implementation in progress by stage (see `2026-12-25-redesign-order.md`).
Redesign candidate R2 of the full review of 2026-12-25. Review items covered: R2, D2, D5 (report side), D6, D7. Read `2026-12-25-redesign-order.md` first.

This spec describes the **target**. Other sessions are adding stopgaps in `netlist.rs`, `reports.rs` and
`terminal_chart.rs` on the current data model today; those should converge to the single table described here,
and the last section of "Staged rollout" says how.

Path shorthand: `core/` = `src-tauri/crates/madake-core/src/`, `mcp/` = `src-tauri/crates/madake-mcp/src/`.
Line numbers are those of commit `73ceb2e`. Sources `[S1]`... are at the end. Examples are invented.

## Problem

The drawing stores lines. Every output that needs a physical connection works it out again, each in its own way.

- A `Wire` is a polyline with one colour, one size, one length and one text (`core/model.rs:1296-1324`). It has
  no ends as data: no From, no To, no termination. A terminal block is a symbol with text attributes
  (`jumpers`, `terminal_numbers`, `accessories`, `swapped`; `core/terminal_chart.rs:46`, `:50`, `:435`, `:1136`),
  not an object (`core/terminal_chart.rs:178-180`).
- **D6**: the wire list has one row per drawn `Wire` (`core/reports.rs:651-675`). An end is resolved only when it
  sits exactly on a pin or a label (`core/reports.rs:425-467`); an end on a junction or on another wire is empty
  (`core/reports.rs:465`, `:581`). A label is followed on its own sheet only (`core/reports.rs:496-518`), so a
  destination on another sheet is not found. The list is therefore a list of drawn segments, not From-To.
- **D2**: a terminal jumper is drawn and listed and is not a connection: `jumper` does not occur in
  `core/netlist.rs`, `core/spice.rs`, `core/verify.rs`, `core/sim.rs`, `core/xref.rs`, `core/reports.rs`,
  `core/plc.rs` or `core/panel_wiring.rs` (search of commit `73ceb2e`).
- **D7**: the terminal chart reads wires only, by matching a wire vertex to the terminal point
  (`core/terminal_chart.rs:1285-1308`); the PLC report and the panel wiring report also read wires only, with
  the netlist's point-on-wire test (`core/plc.rs:306-325`, `core/panel_wiring.rs:62-82`). A cable core assigned straight to a pin
  (`CoreEnd::Pin`, `core/model.rs:1121-1136`) is a connection in the netlist (`core/netlist.rs:558`) and appears
  in none of them. The simulation ignores cables (`core/spice.rs:242-253`).
- The three reports and the netlist use three different tests for "this wire is on this pin": any point of a
  segment (`core/netlist.rs:484-487`), a vertex (`core/terminal_chart.rs:1287`), the first or last point
  (`core/reports.rs:546`).
- Two kinds of cable live in one struct: a definition line over drawn wires, which the netlist ignores
  (`core/netlist.rs:420`), and a run with assigned ends, which it follows (`core/netlist.rs:393`). A cable has
  one size and one length; a core has a name and a colour (`core/model.rs:1024-1052`, `:1091-1106`). Both ends of
  a run must be on one sheet (`docs/superpowers/specs/2026-10-25-cable-breakout-design.md:236`).
- The inside and the outside of a terminal are decided by where the pin is on the paper
  (`core/terminal_chart.rs:1337`).
- Ferrules, crimp terminals and mark tubes do not exist in the code (search of `src/`, `src-tauri/`,
  `freecad-addon/`); the gap is recorded in `docs/internal/specs/reproduction-gaps.md:81`.
- The netlist is per sheet (`core/netlist.rs:363`); the project netlist joins sheets by label name only
  (`core/xref.rs:461-465`, `:501-516`) and is used by few callers (`core/verify.rs:84`, `:122`,
  `core/xref.rs:572`, `core/draft.rs:473`). The Link API and MCP return one sheet (`mcp/link_api.rs:118-125`,
  `mcp/lib.rs:1982-1989`).
- The FreeCAD add-on writes a length to a wire entity, and pairs 3D segments with wire ids by position in a
  list (`freecad-addon/madakecad_link/routes.py:43-72`), which is arbitrary for a net with three or more parts.

## How established tools model it

- **EPLAN.** Lines between connection points are graphics until connections are generated; a generated
  connection is an object with a source and a target, and takes its data from project settings, potentials or
  connection definition points [S1]. A connection has, per end, a wire termination processing, a sleeve
  cross-section and a stripping length, besides colour, cross-section, length and part [S2]. Inside a net the
  order of targets is given by the direction of the T-node symbols; with point junctions the order is not read
  from the drawing and the pairs are stored in a net definition point [S3][S4]. A cable is a cable definition and
  connections become its conductors by sharing its tag [S5]. A terminal strip is a device; a multi-level terminal
  has levels; jumpers are wire, saddle, insertable or switching jumpers; the strip editor has one row per
  terminal with internal and external targets [S6][S7][S8][S9]. Terminal diagram, cable diagram and connection
  list are reports generated from that data [S10]. A manufacturing export maps each termination value to a
  machine command, a crimp element and a stripping length [S11].
- **AutoCAD Electrical.** For a wire network with three or more components the From-To pairs are ambiguous; four
  mechanisms decide them in a fixed precedence: an explicit wire sequence, angled tees, shared location, and a
  default sort order [S12]. The From/To report has one line per wire and extra lines for larger networks; cable
  and terminal reports read the same data [S13]. A cable marker on a wire makes it a cable conductor, and the
  catalog tracks used and free conductors [S14]. The Terminal Strip Editor shows internal destination, terminal
  and external destination, and edits levels, jumpers, spare terminals and accessories [S15].
- **Zuken E3.series.** A cable is a device from the component database with a fixed conductor set; conductors are
  assigned to connections and unused ones stay available; terminal plans and connection lists update from the
  same database [S16].
- **Wiring PLAN (with ACAD-DENKI).** From-To information comes from the schematic and part positions from the
  layout; the outputs are a From-To list per panel, circuit class, wire type and size with the crimp terminal
  size per wire, mark tube data and wire cut data [S17][S18].
- **Standards.** IEC 61082-1 lists connection tables in three forms: terminal-oriented, with remote end
  designations, and connection-oriented [S19]. JIS C 2805 covers crimp terminals for copper wire and their
  designation [S20].

Common ground: connections are objects that are generated from the drawing, carry their own end data, and feed
every list. The order inside a net is explicit where the drawing does not say it.

## Proposed model

### 1. Three layers

1. **Drawing**: wires, junctions, labels, cable lines. It says what is joined. It stays as it is.
2. **Project netlist**: one function for the whole project. It joins by drawn wires, junctions, labels across
   sheets, terminal through-connections, **jumpers**, and **cable cores** of both cable kinds. It is the only
   place that decides "this conductor is on this terminal"; the three tests of today are removed.
3. **Connection table**: for each net, the physical conductors, each from one terminal to one terminal. Every
   report, the simulation and the Link API read this table.

```
ConnectionTable = Vec<Connection>            // derived; never stored whole
Connection {
  key: ConnectionKey,                        // { a: EndRef, b: EndRef, ordinal: u32 }, a <= b
  from: EndRef, to: EndRef,                  // direction for printing
  net: NetId,                                // index into the project netlist of this build
  conductor: Conductor,
  wire_ids: Vec<EntityId>,                   // drawn wires on the path, for highlighting
  number: Option<WireNumberId>,              // wire number spec; the text of `Wire.net` until its stage 1
  length_m: Option<f64>, length_source: LengthSource,
  from_end: EndTreatment, to_end: EndTreatment,
  harness: Option<String>,
}
EndRef { device: DeviceId, function: String, terminal: String, side: Option<Side> }
  // device model spec. function = Function.key, so the plug and the socket of a mated pair are different ends.
  // terminal = real terminal number once the resolver of device stage 3 exists, the pin name before that.
  // side = inside | outside, only on terminals of a terminal strip.
CableRef = Entity(EntityId) | Device(DeviceId)          // the `Cable` entity until stage 6, the cable device after
Conductor =
  | Wire   { color, sq, part_no }
  | Core   { cable: CableRef, core: String }
  | Jumper { strip: DeviceId, kind: JumperKind }
  | Internal                                            // through a terminal, a mated connector pair
EndTreatment { kind: none | ferrule | twin_ferrule | ring | fork | pin | other, part_no: String, strip_mm: Option<f64> }
```

### 2. What is stored and what is derived

Derived on every build: the nets, the list of connections, their `wire_ids`, and the conductor data of a wire
connection (colour, size, part from the drawn wires on its path; a disagreement along the path is the diagnostic
`conn.attribute_conflict`).

Stored, because the drawing cannot say it:

```
Project.connection_data: Vec<ConnectionDataEntry>   // { key: ConnectionKey, data: ConnectionData }; a list in the
                                                   // file, because a struct cannot be a JSON object key; indexed in memory
ConnectionData { length_m, length_source, from_end: Option<EndTreatment>, to_end: Option<EndTreatment>, note,
                 number: Option<WireNumberId> }    // number: only with numbering scope `Connection` (wire number spec, stage 6)
Project.net_sequences: Vec<NetSequence>        // NetSequence { ends: Vec<EndRef> }: the order inside one net
Project.termination_rules: Vec<TerminationRule>// { sq range, terminal kind of the device, EndTreatment }
```

- The key of a connection is the pair of terminals it joins. Redrawing a wire does not change it. It changes
  exactly when the From or the To changes, which is when the stored length and terminations must be looked at
  again. Stored data whose key no longer exists is reported (`conn.data_orphaned`) and removed by a command, not
  silently. This is decision 1 below.
- An end treatment that is not stored comes from `termination_rules` (size and the terminal kind of the device,
  which the parts database already has as `terminal_kind`, `core/parts.rs:88`). This is the table of [S11] in
  small.
- A length is stored per connection. `Wire.length_m` (`core/model.rs:1305-1310`) stays as an input for drawings
  without lengths per connection and is used only when the connection has exactly one drawn wire.

### 3. Order inside a net

A net with two terminals has one connection. A net with n terminals has n-1 connections; which ones is decided
in this precedence (the shape of [S12], reduced to what this application has):

1. a stored `NetSequence` whose ends are exactly the terminals of the net;
2. the drawing: terminals are chained in the order in which the drawn wire path visits them, starting from the
   terminal that is first in reading order (sheet, then top to bottom, then left to right); a branch at a
   junction is appended after the trunk;
3. limits from the part: a terminal that accepts one conductor (data on the part, stage 4) is never the middle
   of a chain; the build reports `conn.terminal_overfilled` when no order satisfies the limits.

A terminal strip terminal splits a net into its inside and its outside (the netlist joins them, the table does
not chain through them), so the chart can print both sides.

### 4. Terminal strips, cables and connectors as devices

These are devices of the device model spec, with typed content instead of text attributes.

```
Device.kind = terminal_strip:
  terminals: Vec<Terminal>     // { key, number, level: u8, part_no, spare: bool }; number unique in the strip
  jumpers: Vec<Jumper>         // { from: terminal key, to: terminal key, kind: bar | wire | plug }
  accessories: Vec<Accessory>  // { before: terminal key or end, kind, part_no }
  sides: SideRule              // which pin side of the symbols is internal; explicit, default "left is inside"
Device.kind = cable:
  cores: Vec<Core>             // { key, color, sq: Option<f64>, number: Option<WireNumberId> }
  shield: Option<Shield>       // { grounded, drain_core: Option<core key> }
  length_m, length_source
```

- A strip may be drawn by several symbols on several sheets; each symbol places a range of terminals. Today one
  symbol is one strip (`core/symbol.rs:1608-1656`).
- A jumper may join any two terminals of a strip; today only neighbours are accepted
  (`core/terminal_chart.rs:1107`). The netlist joins the jumpered terminals; the table lists the jumper as a
  connection with `Conductor::Jumper` (D2).
- A core takes its colour and size from the cable part (a core table per cable part in the parts database, as in
  [S14][S16]); the cable-wide size stays as the default (`core/model.rs:1024-1052`).
- Both drawing styles of a cable stay: the definition line marks drawn wires as cores, the run assigns cores to
  ends. Both produce `Conductor::Core`. The two ends of a run may be on different sheets, because a `CoreEnd`
  names a device terminal, not an entity of one sheet.
- A mated plug and socket stay two nets, as today (`docs/13-specification.md:991`); the table links the two with
  an `Internal` connection per pole, from the `plug` function to the `socket` function of the connector device,
  so that a From-To can be followed through the pair. (Decision 4.)

### 5. Reports as views of the table

| Output | Rows |
|---|---|
| Wire list (From-To) | every connection with `Wire` or `Core`; columns of today (`core/reports.rs:381-394`) plus both end treatments |
| Terminal chart and diagram | connections with an end on the strip, grouped by terminal, inside and outside by `SideRule`; jumpers from the strip |
| Cable list | connections with `Core`, grouped by cable; free cores from the device |
| Panel wiring | connections with an end on the device of a footprint |
| PLC I/O | connections with an end on a PLC module terminal |
| Harness table | connections by `harness`; ends, lengths, terminations |
| Mark tube data | one row per connection end: number, text direction, quantity (the content of [S18]) |
| Wire cut list | connections with `Wire`: part, size, colour, length, both terminations |

The report kinds of today (`core/report_sheet.rs:88-107`) keep their names; harness table, mark tube data and
wire cut list are new kinds. `terminal_diagram` already draws from the chart alone (`core/terminal_diagram.rs:9`).

## File format and migration

Prerequisites: the migration chain of the engine spec for stages 3 and later. Stage 1 needs nothing. Stage 2
needs stage 1 of the device model, because an `EndRef` names a device id; terminal strips are already devices
then (without typed content), cables are named by entity through `CableRef` until stage 6.

One `format_version` step per stage that changes the file; numbers are assigned at merge time.

- Stage 3 migration "terminal strips": each `terminal_block_*` symbol (`core/terminal_chart.rs:178-180`) becomes
  a strip device with its terminals; `attrs["jumpers"]`, `["terminal_numbers"]`, `["accessories"]`,
  `["swapped"]` (`core/terminal_chart.rs:46-50`, `:435`) move into the `content` of the strip device that
  device stage 1 created and are removed from the symbol;
  `sides` is set so that every existing chart keeps its inside and outside (`core/terminal_chart.rs:1337`).
- Stage 4 "connection data" and stage 5 "net sequences": additive, the tables start empty; each still gets an
  (empty) entry in the migration table, as the engine spec requires. `Wire.length_m` is kept.
- Stage 6 migration "cables": each `Cable` entity keeps its geometry and gets a cable device with its cores;
  `CoreEnd::Pin { part, pin }` (`core/model.rs:1121-1136`) becomes an `EndRef`.

Old files open at every stage. A newer file is refused by an older build (`core/io.rs:145-159`).

## Commands

All through `Engine::execute`, each with an inverse.

| Command | Does | Inverse |
|---|---|---|
| `SetConnectionData { key, data }` | Stores or clears length and end treatments of one connection | the previous data |
| `SetConnectionLengths { lengths: Vec<(key, length_m, source)> }` | Bulk length write (FreeCAD) | the previous lengths |
| `SetNetSequence { ends }` / `RemoveNetSequence { ends }` | Fixes or frees the order of one net | the previous sequence |
| `SetTerminationRules { rules }` | Replaces the rule table | the old table |
| `PruneConnectionData` | Removes data whose key no longer exists | restores it |
| `SetStripTerminals`, `SetStripJumpers`, `SetStripAccessories`, `SetStripSides` | Edit a strip device | the old value |
| `SetCableCores { cable, cores }`, `AssignCore { cable, core, end_a, end_b }` | Edit a cable device | the old value |

Changed: `SetWireLengths` (`core/command.rs:287-303`) stays for one release and is applied to the connection
that owns the wire when there is exactly one. `RenumberTerminals`, `SetTerminalNumbers`, `SetTerminalLevels`,
`InsertSpareTerminals` (`core/command.rs:192-241`) act on the strip device from stage 3 on (they write the
symbol attribute until then). `AddCable`
(`core/command.rs:896-917`) creates the cable device together with the entity.

No command stores a connection. Topology is edited by drawing.

## Effects

- **Netlist**: `extract_netlist_project` (`core/xref.rs:461-465`) becomes the one netlist, in the netlist module,
  with jumpers and both cable kinds. The per-sheet functions (`core/netlist.rs:363-369`) become filters of it.
  A cache keyed by sheet revision is in the engine spec.
- **Reports**: as in the table above. The wire list resolves T-junctions and other sheets (D6); the chart, the
  PLC report and the panel wiring show cable cores (D7) and real terminal numbers (D5).
- **Verification**: `conn.attribute_conflict`, `conn.data_orphaned`, `conn.terminal_overfilled`,
  `conn.sequence_stale`, `conn.termination_missing` (off by default), `strip.jumper_unknown_terminal`. The
  cable checks (`core/cable.rs:22-28`) stay.
- **Simulation**: the deck is built from connections (one resistor per connection from length and size, 1 mΩ
  when unknown, as `core/spice.rs:344-347` does per wire today), so jumpers and cores conduct and other sheets
  are included. Details in the electrical spec.
- **MCP**: `get_netlist` gains `scope: project`; new `get_connections` (filters: device, strip, cable, net) and
  `set_connection_data`; `connect_cable` (`mcp/lib.rs:1886`) creates the cable device.
- **Link API**: `GET /api/v1/netlist?scope=project`, `GET /api/v1/connections`, and the commands above through
  `POST /api/v1/commands` (`mcp/link_api.rs:146-183`).
- **CLI**: `madake connections [--device TAG] [--strip TAG] [--cable TAG]`; `madake export wire-list` and the
  other report kinds keep their names; new kinds `harness`, `mark-tubes`, `wire-cut`.
- **FreeCAD add-on**: routes are made per connection (two device ids and two terminals), which removes the
  positional pairing of `routes.py:43-72`; lengths are written with `SetConnectionLengths`. `mech_links` for
  parts are keyed by device (device model spec); a link to a wire entity is replaced by a link to a connection
  key. Geometry stays owned by FreeCAD, electrical data by MadakeCAD, as today.
- **KiCad and DXF**: the drawing export is unchanged (wires, junctions, labels; `core/kicad.rs:740-841`,
  `core/dxf.rs:1264-1339`). Jumpers and cables are not part of those drawings today
  (`docs/superpowers/specs/2026-10-25-cable-breakout-design.md:169`) and stay out; the connection table is
  exported as CSV instead. Import produces drawings only; connection data starts empty.

## Staged rollout

1. **One netlist.** Project netlist with jumpers and both cable kinds; one "conductor on terminal" test;
   per-sheet views. Outputs change only where they were wrong (D2). No file change.
2. **Connection table.** Derived From-To with the default order; wire list, terminal chart, PLC report and panel
   wiring read it (D6, D7, D5 with the resolver of the device model). No file change.
3. **Terminal strips as devices.** Migration, strip commands, explicit sides, jumpers between any terminals,
   strips over several symbols.

   As built (format 40):
   - `Device.content` holds `{ terminals, jumpers, accessories, sides }` (types in `core/strip_content.rs`, behaviour in `core/strip.rs`). The terminal key is
     the pole number plus the level letter (`5`, `2a`); `terminals` lists only numbers that differ from the key.
     `part_no` and `spare` per terminal are not stored: nothing reads them, and a spare is derived from the table.
   - The symbol attributes `terminal_numbers`, `jumpers`, `accessories`, `swapped`, `strip_ties` and
     `strip_side` are a view of the content, like the reference. They are not written to the file. An edit that
     changes them (`update_entity`, `place_symbol`, templates, macros, import, paste) is taken into the content.
   - A symbol draws the poles 1..n. `attrs["strip_poles"]` (`5-8`, `1-4,9`) names others. Symbols with the same
     reference and disjoint poles are one strip; overlapping poles stay a duplicated reference.
   - `sides.internal` is the symbol-local side. Migration takes the side that was left (or top) on paper, so
     every chart keeps its inside and outside.
   - A jumper that was refused before (terminals that are not neighbours) is kept as `rejected`: it connects
     nothing and the chart reports it.
     The same holds for a plain number on a multi-level strip (`1-2`), which was refused too. Setting the pair
     again replaces the refused one. A strip without a reference has no device, so its refused jumpers become
     unreadable text (`1-3?`).
   - Terminal numbers are unique within a strip. An edit that would repeat one, also by joining two strips, is refused.
   - Moving `strip_poles` moves the content with the symbol, and grouping is decided again.
   - `SetTerminalNumbers`, `RenumberTerminals`, `SetTerminalLevels` and `InsertSpareTerminals` act on every
     symbol of the strip. An inserted pole gets the next unused pole number.
   - A jumper bar is drawn only between neighbours on one symbol (no approved drawing for the other cases).
   - A jumper between two symbols of a strip is simulated (`spice.rs`).
4. **Connection data.** Lengths and end treatments per connection, termination rules, terminal capacity from
   the part; FreeCAD write-back per connection.

   As built (format 41):
   - The key of stored data is the pair of drawn terminals, `{ entity, pin, side?, contact? }`, not
     `{device, function, terminal, side}`: it survives renumbering and renaming without rewriting keys. There is
     no `ordinal`, because the table never holds two connections between the same pair.
   - `Project.connection_data` holds `{length_m, length_source, a_end, b_end, note}` per key. Data whose
     connection is gone is kept, reported as `conn.data_orphaned`, never applied to another connection, and
     removed only by `prune_connection_data`. It applies again when the same pair is connected again.
   - A connection made of one whole wire keeps its length on the wire too. Calculations and the parts list use
     recorded lengths. The sheet prints a recorded length once, on the longest wire of the connection, so wire
     notes, the wire legend and the wire list agree; `listing().printed_lengths` tells the screen which wires
     differ from their own `length_m`. A wire that two connections share gets the sum. If one of them has no
     recorded length, a length entered for the whole wire stays.
   - A recorded length of a cable core goes to the wire list only. The cable holds the length for calculations.
   - Deleting a recorded length also clears the wire when the wire holds the same length. A different length was
     entered on its own and stays. `SetConnectionLengths` with null clears both.
   - A key may name any drawing of a terminal. A write goes to the entry that already applies to the connection.
     Changing the levels of a strip renames the pins in the keys (`1` to `1a`).
   - `SetConnectionData` takes a list. Rules match a size range and a strip terminal kind; a rule per number of
     conductors and `conn.termination_missing` are not built.
   - Capacity is `terminal_max_wires` / `terminal_max_sq` of the part (symbol attributes), entered through the
     parts API. A one-conductor terminal is reported when overfilled but the default order does not move it to an
     end of the chain; that belongs with net sequences (stage 5).
   - The screen had no order controls (added in stage 5) and has no rule editor (no approved design).
5. **Net sequences.** Editing the order of a net in the interface (designed first, per the project's design workflow).

   As built (format 42):
   - `Project.net_sequences` holds terminals as in connection keys (`EndRef`), so an order survives renumbering,
     renaming, moving and rerouting.
   - The unit of an order is the set of terminals joined by drawn wires, junctions, labels and cores. The two
     sides of a strip terminal are separate units; jumpers are not part.
   - An order applies only when its terminals are exactly those of the unit and nothing drawn contradicts it;
     otherwise the drawing order is used and `conn.sequence_stale` says why. Refused: a one-conductor terminal in
     the middle, a cable core used twice or torn from its pair, a stacked pair or a wire with its own entered
     length torn apart, and, when the pairs change, wires of the unit that differ in colour, size, part number or
     wire number.
   - A sequence only changes which tree paths are one connection. The union of the paths stays the same, so no
     wire is lost or counted twice.
   - Records of pairs that are no longer connections stay as data without a connection and are never moved to
     another pair. A wire length that only mirrored such a record is cleared with it and comes back with the pair.
   - The default order moves a one-conductor terminal that would hold two conductors to the nearer end (only
     for parts with `terminal_max_wires` = 1). This is the only change for drawings without a stored order. The
     terminal stays where it is drawn when the move would leave a recorded length or end treatment without its
     connection; `conn.terminal_overfilled` then reports it.
   - After a net is split and one part gets a new order, the old order stays until the other part is confirmed too,
     and is reported on that part. The finding opens the dialog, also when the net has no wire left.
   - Voltage drop is still calculated from drawn wires, so the order alone does not change it; recorded lengths
     reach the calculation through the connections, and a record without a connection is not used. Building the
     deck from connections is not done, so the drop can be understated for a terminal that an order moves further
     from the source. The assumptions of the check and the simulation say so while an order is in use.
   - The count in the dialog is the number of connected pairs that are new, so a reversed pair does not count.
   - No control returns an end treatment to the rule's proposal (screen 35 has none). Check variants
     do not use sequences. Adopting a variant keeps the orders of the original sheet, because its entity ids stay.
6. **Cables as devices.** Cores from the part, runs across sheets, shield drain as a core.

   As built (format 43):
   - `Cable.device` links a drawing to a `cable` device. `Device.content` has `core_count`, `sq`, `length_m`,
     `shield`, `cores` and `defined`; the part number is the device part. `length_source` and `Core.number` are
     not stored (nothing reads them).
   - Drawing fields are views of the device and are still written to the file. Layout-comparison sheets point at
     the device and never change it.
   - Drawings join one device only with equal data and disjoint core names; otherwise they stay apart and
     `erc.cable_core_duplicate` reports the shared cores (also two drawings with one reference on one sheet).
   - The core table is collected from the drawings until `set_cable_cores` (or the part's table) defines it;
     `erc.cable_core_free` is reported only for a defined table.
   - `drain_core` has no screen; migration sets none, so no existing net changes.
     In an older file, a drawing without any cores never joins another one: nothing shows that it is the same run.
   - Run ends on other sheets join nets in the project netlist, verification (project and sheet), wire numbering,
     the borrowed numbers of blank wires, the DC and AC calculations and the connection table. Layout-comparison
     sheets are not joined to other sheets, but keep these ends, and adopting one keeps them in the drawing.
     Duplicating a sheet or pasting a cable leaves such an end open in the copy, and verification reports it.
   - The resistance, the voltage drop and the ampacity use the size of each core (`Core.sq`, else the cable's).
   - Cable numbers are proposed over the whole project.
7. **Manufacturing outputs.** Harness table, mark tube data, wire cut list.

   As built (no file change):
   - Report kinds `harness`, `mark-tubes`, `wire-cut` (`core/manufacturing.rs`), read from the connection table only.
   - Rows are wire and core connections. Jumpers, stacked terminals and mated poles have no row. A second wire or
     core directly between two terminals that are already connected is a real conductor, so it has its own rows, with
     its own length and the termination of the rules. Other wires that make no connection are counted in a note.
   - The wire cut list has wire connections only: a cable core is not cut as a single wire. It adds no allowance.
   - The harness table has one row per connection with a harness boundary among the wires on its path, also
     those it shares with another connection: its conductor runs there. The harness column of the wire list keeps its
     rule (own wires only), so a branch can be blank there. A boundary without a name prints `(名前なし)`. A cable reference
     is not a harness, although the wire list prints it in its harness column. Equal names are one harness; a
     connection through two harnesses is one row naming both. Others are counted in a note.
   - A core without a number of its own prints the wire number of its net in the three outputs (blank or the net
     name in the wire list, as before).
   - Mark tube data has one row per connection end, quantity 1. It has no text direction: neither the drawing nor
     a setting holds one, and no convention is assumed.
   - A length is the one of the wire list; a missing one stays blank and is counted.
   - They are not part of the default PDF book, so the book of an existing drawing is unchanged. The report dialog
     lists them; the ribbon has no buttons for them (no approved design).
   - The connection table lists jumpers in the order of their terminals (it followed internal ids), and orphaned
     data is listed by terminal.

**Convergence of today's stopgaps.** A stopgap that makes `netlist.rs` read jumpers from the symbol attribute, or
makes a report follow a net, is a partial stage 1 or 2. When stage 1 lands, the jumper reading moves behind the
one netlist function; when stage 2 lands, each report's own end resolution (`core/reports.rs:425-518`,
`core/terminal_chart.rs:1285-1308`, `core/plc.rs:306-325`, `core/panel_wiring.rs:62-82`) is deleted, not kept
beside the table. The tests those sessions write stay as tests of the table.

## Test plan

- Netlist: a jumper joins two terminals; a core assigned pin to pin is in the net of both pins; a label joins
  two sheets; a mated pair stays two nets; a wire end on the middle of a wire without a junction does not join
  (as `core/netlist.rs:352` states today).
- Table: two terminals give one connection; a T with three terminals gives two, in drawing order; a stored
  sequence overrides it; a sequence naming a terminal that left the net is reported and ignored; a one-conductor
  terminal is never mid-chain; redrawing a wire keeps the key and its stored data; moving a wire end to another
  terminal orphans the data and reports it.
- Reports: wire list rows for the T case, for another sheet, for a core without a breakout wire; chart with a
  core on a terminal; chart sides after mirroring the symbol stay as stored; a renumbered terminal in every
  report.
- Migration: strips with jumpers, custom numbers, accessories and swapped sides give the same chart CSV before
  and after; cable runs keep their cores.
- Commands: each command and its undo; prune and its undo.
- Link API, MCP, CLI: connections with each filter; lengths written by key.
- FreeCAD add-on (pure Python): route stubs per connection; length commands by key.

## Decisions for the user

Decided on 2026-12-27: the user approved the redesign; every recommendation below is adopted.

1. **Stored or derived connections.** (a) Derived table plus stored data keyed by the terminal pair (proposed).
   (b) Connections stored in the file and reconciled after every edit, as EPLAN generates them [S1].
   Recommendation: (a). (b) makes every drawing edit also edit a second structure inside the same undo step, and
   a reconciliation error loses data; (a) keeps the drawing as the only source of topology and stores only what
   cannot be drawn.
2. **Default order in a net.** (a) Follow the drawn path from the first terminal in reading order (proposed).
   (b) Sort by device location, then tag. (c) Require the user to fix every net of three or more.
   Recommendation: (a) until devices have locations, then offer (b) as a project setting, the way [S12] ranks
   shared location above the default sort.
3. **Where the inside of a terminal is.** (a) Stored per strip, default "left on paper" (proposed). (b) Keep
   paper position. Recommendation: (a); mirroring a symbol must not swap the chart.
4. **Mated connector pairs.** (a) Two nets, linked in the table by an internal connection (proposed). (b) Join
   plug and socket into one net. Recommendation: (a); it keeps today's verification and wire numbers per side,
   and still lets a report follow the pair.
5. **Scope of end treatments in the first version.** (a) Kind, part number and stripping length (proposed).
   (b) Also crimp height, pull-off length and machine codes as in [S11]. Recommendation: (a); (b) only when a
   specific wire processing machine is targeted.
6. **`Wire.length_m`.** (a) Keep as a fallback input (proposed). (b) Migrate into connection data and remove.
   Recommendation: (a). Removing the field is not part of this rollout; it is decided again after stage 4 has been
   in use, because two places for one length will eventually disagree.

## Sources

- [S1] EPLAN Help, "Connections: Principle":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2026/Content/htm/connectionbrowsergui_k_prinzipverbindungen.htm
- [S2] EPLAN Help, "Connection Properties":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2025/Content/htm/connectionbrowsergui_k_verbindungseigenschaften.htm
- [S3] EPLAN Help, "Connection Symbols: Representation of the Connection Direction":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2022/Content/htm/egedgui_k_darstellungverbindungspunkte.htm
- [S4] EPLAN Help, "Net-Based Connections: Principle":
  https://eplan.help/en-us/Infoportal/Content/Plattform/2.9/Content/htm/netbasedwires_k_prinzip.htm
- [S5] EPLAN Help, "Definition of Cables":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2.9/Content/htm/cablegui_k_arbeitsweise.htm
- [S6] EPLAN Help, "Using Main Terminals":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2026/Content/htm/terminalgui_k_hauptklemmen.htm
- [S7] EPLAN Help, "Multi-level Terminals":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2025/Content/htm/terminalgui_k_mehrstockklemmen.htm
- [S8] EPLAN Help, "Creating Jumpers":
  https://www.eplan.help/en-US/Infoportal/Content/Plattform/2026/Content/htm/terminalgui_h_brueckenarbeiten.htm
- [S9] EPLAN Help, "Dialog Edit terminal strip":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2024/Content/htm/stripmanagementgui_d_klemmenleistebearbeiten.htm
- [S10] EPLAN Help, "Function-related Reports":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2022/Content/htm/formgeneratorgui_k_funktionsbezogen.htm
- [S11] EPLAN Help, "Tab Wire termination processing (Komax - Zeta)":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2025/Content/htm/productionwiringgui_r_verbindungsendebehandlungkomax.htm
- [S12] Autodesk Help, AutoCAD Electrical, "About Controlling Wire From/To Report Connection Sequencing":
  https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Electrical/files/GUID-15059C10-5FFD-4AD6-AD0F-94E31A094939.htm
- [S13] Autodesk Help, "About Schematic Reports":
  https://help.autodesk.com/cloudhelp/2019/ENU/AutoCAD-Electrical/files/GUID-984D9F7F-80D5-44AD-BCFD-6EAE759E4220.htm
- [S14] Autodesk Help, "About Cable Markers":
  https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-Electrical/files/GUID-931A0934-FDAD-4B1C-9843-ABE35205112C.htm
- [S15] Autodesk Help, "Terminal Strip Tab (Terminal Strip Editor Dialog Box)":
  https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-Electrical/files/GUID-A6F3EEF1-5099-4642-80C4-439E68D302E4.htm
- [S16] Zuken, "First Steps: Getting Acquainted with E3.series":
  https://www.zuken.com/doc/e3/series/en/Content/quicktour_e.pdf
- [S17] Zuken Alfatech, "基本機能- 盤配線支援システム Wiring Plan 2D/3D":
  https://www.alfatech.jp/products/acad-wp/function2.html
- [S18] Zuken Alfatech, "マークチューブ/器具ラベル出力オプション チューブマーカーリンク":
  https://www.alfatech.jp/products/hotmarkerlink/
- [S19] IEC 61082-1:2014 preview (contents: 9.3 connection tables):
  https://assets.vde-verlag.de/iec-normen/preview-pdf/info_iec61082-1%7Bed3.0%7Db.pdf
- [S20] JIS C 2805:2010 preview (scope and contents):
  https://webdesk.jsa.or.jp/preview/pre_jis_c_02805_000_000_2010_j_ed10_ch.pdf

Not confirmed from a public page, and therefore not relied on: wire list column names of Japanese tools (only
feature descriptions are public), a marking sleeve field in EPLAN, wire end fields in E3.series, and the models
of SEE Electrical and WSCAD.
