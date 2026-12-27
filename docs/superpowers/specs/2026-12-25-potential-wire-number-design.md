# Potential and wire number (design)

Date: 2026-12-25. Status: approved on 2026-12-27, implementation in progress by stage (see `2026-12-25-redesign-order.md`).
Redesign candidate R3 of the full review of 2026-12-25. Review items covered: R3, D8, D9. Read
`2026-12-25-redesign-order.md` first.

Path shorthand: `core/` = `src-tauri/crates/madake-core/src/`, `mcp/` = `src-tauri/crates/madake-mcp/src/`,
`cli/` = `src-tauri/crates/madake-cli/src/`. Line numbers are those of commit `73ceb2e`. Sources `[S1]`... are
at the end. Examples are invented.

## Problem

One text field on each drawn wire is used as three things: the name of the net, the printed wire number, and
the mark of "this was typed by a person".

- The field is `Wire.net: Option<String>` (`core/model.rs:1314-1316`). Nothing is stored on a net; nets are
  derived from the drawing each time. The net's number is picked from its wires (`core/netlist.rs:98-100`,
  `:816`), and the same value is the net name when there is no label (`core/netlist.rs:91`, `:816-819`).
- "Generated" means "all digits" (`core/wire_no.rs:30-32`). A number typed by a person, if numeric, is
  indistinguishable from a generated one and is replaced by a renumber (`core/wire_no.rs:66-79`). **D9**: there
  is no fixed state (search of `core/` for `locked`, `fixed`, `pinned` finds none on wires).
- **D8, duplicates.** Numbering works per sheet net (`core/wire_no.rs:59-60`); with one sheet given, only that
  sheet's kept names are reserved (`core/command.rs:1135-1141`), so the same number can be issued on two sheets.
  The number is a copy on every wire, and net membership is recomputed from geometry, so cutting a net leaves
  the same number on both parts, and joining two numbered nets leaves two numbers on one net; the winner is the
  non-numeric one, then the smaller **string**, so `"10"` wins over `"9"` (`core/netlist.rs:238-245`). No check
  reports any of this (`core/verify.rs` has no reference to wire numbers).
- The line range the review cites for split and merge (`core/command.rs:1154-1168`) is the write loop of the
  renumber command. There is no split or merge command at all (`core/command.rs:10-293`); the two cases happen
  as side effects of drawing and deleting.
- Outputs disagree about the same net. The paper prints one number per net (`core/svg.rs:1311-1334`). The canvas
  groups wires by equal text, not by net (`src/canvas/wireNumbers.ts:41-67`). The wire list prints each wire's
  own text (`core/reports.rs:666`). The terminal chart joins the texts of touching wires with `/`
  (`core/terminal_chart.rs:1396-1399`). The properties panel writes the number to the selected wire only
  (`src/components/propertyCommands.ts:46-60`).
- Numbers are consecutive integers; there is no format, prefix, sheet or line part
  (`core/wire_no.rs:117-126`). A net with a label is never numbered (`core/wire_no.rs:66-79`), and numbers are
  not resolved across sheets; the cross-reference table lists every member's number (`core/xref.rs:576-590`).
- A cable core that joins two pins without a drawn wire has no number at all (`core/reports.rs:688-697`).
- Nets have no electrical attributes (voltage, AC or DC, PE), so the verification cannot tell a 24 V net from a
  200 V net; the review lists "mixed voltage classes" and "missing PE" among the checks that are missing.

## How established tools model it

- **EPLAN.** Potential and signal are separate from the connection: a potential definition point gives a name,
  a type (L, N, PE, +, M, -, shield) and a value to the whole potential, and conflicting types are an error
  [S1]. Numbering designates connections in a second step after placing the points that carry the designation
  [S2]. A format group has a range that decides which connections share one designation: individual connection,
  net, signal or potential; formats may use device, signal and potential properties and counters [S2]. Both
  potential-oriented and connection-oriented numbering are supported, manual and automatic designations coexist,
  and single connections can be excluded [S3]. A run overwrites all, all except those marked "manually set", or
  none; identical designations can be avoided in the selection, in the project, or per counter range; a
  designation can be shown once per page and range [S4]. A counter has a start, an increment, a minimum number
  of digits and a direction [S5].
- **AutoCAD Electrical.** A wire network carries one normal or one fixed wire number; a fixed number is not
  changed by a later run [S6][S7]. The format must contain the number part and may add sheet, drawing and wire
  layer; the number is sequential or based on the line reference [S6]. A project option numbers each wire
  instead of each network, and a format can be set per wire layer [S8]. A run tags all wires or only new ones,
  for the project, a drawing or picked wires [S9]. One kind of terminal keeps the wire number on both sides and
  another forces a new number [S10]. A source arrow and its destination arrows carry the wire number to other
  drawings [S11]. The audit lists missing and duplicated wire numbers [S12].
- **ACAD-DENKI.** Wire numbers are entered by hand or automatically for a range, a drawing or the project, with
  a project-wide list and a check, while editing, for duplicate numbers and for different numbers on one net
  [S13].
- **Standards and practice.** IEC 60204-1 (as read from a public copy of the 2006 EN text, see Sources) requires each conductor to be identifiable at each termination in
  accordance with the technical documentation, and recommends number, letter, colour or a combination [S14].
  IEC 62491 gives rules for labelling cables and cores [S15]. No public Japanese standard for wire numbers was
  found; a patent's background section states the usual rule: one number per same-potential wiring, unique over
  all drawings [S16]; practitioner pages describe the number changing at each device in the main circuit and
  voltage-named control buses [S17].

Common ground: the potential is a property of the net; the number is a designation given to a chosen scope by a
project rule; a person's number is marked and survives; duplicates are checked across the project.

## Proposed model

### 1. Three things, three places

| Thing | What it is | Where it lives |
|---|---|---|
| Net | Conductors that are joined. Derived, project-wide. | Nowhere; built by the project netlist (connection spec) |
| Potential | Name and electrical class of a net: `P24`, DC, 24 V; `PE` | A definition placed on the net |
| Wire number | The text printed on the drawing and on the wire | A table in the project |

```
NetLabel.potential: Option<PotentialDef>      // a label can define the potential of its net
PotentialDef { kind: Dc | Ac | Pe | Signal | Unknown, nominal_v: Option<f64>, pole: L1|L2|L3|N|Plus|Minus|None }

Project.wire_numbers: BTreeMap<WireNumberId, WireNumber>
WireNumber { id, text: String, state: Auto | Manual | Issued, seq: u64 }   // seq: order of issue, project counter
Wire.number: Option<WireNumberId>             // replaces the number role of Wire.net
Core.number: Option<WireNumberId>             // cable cores (connection spec)
Wire.net_name: Option<String>                 // replaces the name role of Wire.net; rarely used, labels are preferred

Project.wire_numbering: NumberingRule
NumberingRule {
  scope: Net | Connection,
  through_terminal: Keep | Change,            // does a terminal strip terminal start a new number
  format: Vec<Token>,                         // Text(s) | Sheet(digits) | ZoneRow | ZoneCol | PotentialName | Counter(digits)
  counter_reset: Project | Sheet | Potential,
  start: u32, step: u32, exclude: Vec<Range>,
  unique_in: Project | Sheet,
  show: EveryWire | OncePerSheet,
}
```

- **A number is an object, wires point at it.** All wires of one net point at one number. Changing the text
  changes it everywhere at once, and the state is not guessed from the digits.
- **States.** `Auto`: issued by a run, may be replaced by a run. `Manual`: typed by a person, kept by every run
  unless the run says "all" (the "manually set" mark of [S4], the fixed number of [S7]). `Issued`: the drawing
  has been released with this number; no run changes it and editing it asks for confirmation. `Issued` is set
  by a command for a selection or the whole project.
- **The potential is not the number.** A label names a net and may define its potential. The potential name can
  be used inside the number format (`P24-3`) but changing a number never renames a potential. `PotentialDef`
  is what the electrical spec reads for voltage class and PE checks.
- **Net name order** stays label, then number, then generated (`core/netlist.rs:91`), with `net_name` beside the
  label.

### 2. Numbering rules

Presets, each a `NumberingRule`:

| Preset | scope | format | reset | Typical use |
|---|---|---|---|---|
| Sequential (default, as today) | Net | `Counter` | Project | Small panels |
| Sheet and line | Net | `Sheet(2) ZoneRow Counter(1)` | Sheet | Finding a wire from its number, the reference-based numbering of [S6] |
| By potential | Net | `PotentialName "-" Counter` | Potential | Control buses named by voltage [S17] |
| Per connection | Connection | `Counter` | Project | Each conductor its own number; needs the connection table |

- `through_terminal: Keep` gives one number on both sides of a terminal, `Change` starts a new one; these are
  the two terminal behaviours of [S10]. With `Keep` the scope "net" includes the terminal through-connection;
  with `Change` the net is split at strip terminals for numbering only.
- Order of issue stays top to bottom, then left to right, by the net's top-left point
  (`core/wire_no.rs:43-55`, `:88-93`), sheet by sheet.
- A net that continues on other sheets through labels is one net of the project netlist and gets one number;
  it is printed once per sheet (`show: OncePerSheet`, the option of [S4]). Today such a net gets none.
- `ZoneRow` uses the sheet's zones (`core/model.rs:372-373`); a true ladder line reference does not exist in
  this application and is out of scope.

### 3. Runs

`RenumberWires { target: Project | Sheets(ids) | Nets(anchors), mode: New | ExceptManual | All }`

| Mode | Auto | Manual | Issued |
|---|---|---|---|
| New (default) | keep | keep | keep |
| ExceptManual | replace | keep | keep |
| All | replace | replace | keep; a run never changes an issued number |

Every run reserves all texts that it does not replace, over the whole project when `unique_in` is `Project`,
whatever the target. This closes the cross-sheet duplicate of D8.

### 4. Split and merge

Nets change when the drawing changes. The number table makes both cases visible and gives each a rule.

- **Split** (one number on two nets after the edit). Detected as: two nets of the project netlist contain wires
  that point at the same `WireNumberId`. The part that contains the number's anchor wire (the top-left one,
  the same rule as the order of issue) keeps it. The other part is reported as `wireno.shared_by_nets`; a run in
  mode `New` gives it a new number. Nothing is changed without a run, because a wire that is being redrawn
  splits and rejoins many times.
- **Merge** (two numbers on one net). Reported as `wireno.net_has_two`. The number shown is chosen by state,
  `Issued` over `Manual` over `Auto`, then by order of issue (`seq`); never by string order. A run makes all
  wires of the net point at the winner and removes a losing number when the run's mode may replace its state
  (the table in section 3): a losing `Auto` in any mode, a losing `Manual` only in mode `All`, an `Issued`
  never. What remains stays as a diagnostic until a person decides.
- **New wire on a numbered net.** The properties panel and every report read the number from the net, so the
  wire shows it at once; the next run writes the pointer.
- **Duplicates.** `wireno.duplicate_text`: two numbers with equal text inside `unique_in`.
- **Orphans.** A number no wire or core points at is removed by the command that removed the last pointer, and
  restored by its inverse.

## File format and migration

Prerequisite: the migration chain of the engine spec. One `format_version` step for stage 1 (below) and one
additive step for stage 5 (`NetLabel.potential`); numbers assigned at merge time.

Migration "wire numbers" (stage 1). It needs the nets of the old file, so it is a typed step in the sense of
the engine spec (section 5): it runs after deserialisation, with `Wire.net` kept readable as a legacy field.
Per project:

1. For each net, collect the non-empty `Wire.net` values of its wires.
2. One value, all digits: one `WireNumber { text, state: Manual }`; every wire of the net points at it.
   (`Auto` instead if decision 3 goes the other way.)
3. One value, not all digits: one `WireNumber { state: Manual }`, and the same text as `net_name`, so the net
   keeps its name.
4. Several values: one number per distinct value, each wire keeps pointing at its own; the result is the
   `wireno.net_has_two` diagnostic. The number `pick_wire_no` chose (`core/netlist.rs:238-245`) gets the
   lowest `seq` of the net, so it wins the merge rule of section 4 and the drawing does not change.
5. `wire_numbering` = the Sequential preset, `unique_in: Project`, `through_terminal: Keep`.
6. `Wire.net` is removed from the file.

No number text changes in the migration. (Decision 3 is about whether old numeric numbers become `Auto` or
`Manual`; the steps above follow its recommendation.)

## Commands

All through `Engine::execute`, each with an inverse.

| Command | Does | Inverse |
|---|---|---|
| `SetWireNumber { anchors: Vec<wire or core>, text, state, allow_duplicate: bool }` | Gives the net of the anchors one number: all its wires and cores point at it. Empty text clears. Refuses a duplicate text unless `allow_duplicate` | the previous pointers and numbers |
| `SetWireNumberState { ids, state }` | Auto / Manual / Issued | the previous states |
| `RenumberWires { target, mode }` | As in section 3 | the previous pointers and numbers |
| `SetWireNumbering { rule }` | Replaces the project rule; does not renumber | the old rule |
| `SetPotential { label_id, potential }` | Sets or clears the potential on a label | the old value |

Replaced: `SetWireNumbers { sheet_id, numbers }` (`core/command.rs:172-175`), which writes one wire
(`core/command.rs:1846-1883`), is accepted for one release and applied as `SetWireNumber` on that wire's net.
`RenumberWires { sheet_id, mode, start }` (`core/command.rs:164-170`): `append` maps to `New`, `renumber` to
`ExceptManual`, `start` to the rule's start for that run.

Patches: `WireNumberUpserted`, `WireNumberRemoved`, `WireNumberingChanged`; wire entities are sent as today.

## Effects

- **Netlist**: `Net.wire_no` (`core/netlist.rs:100`) is the text of the net's number chosen by state; a new
  field lists the other numbers when there are several. `Net.potential` is added.
- **Canvas**: draws numbers per net from the backend's answer instead of grouping equal strings
  (`src/canvas/wireNumbers.ts:41-67`), so screen and paper agree.
- **Reports**: wire list, terminal chart, PLC report, panel wiring, cross-reference table and mark tube data
  print the net's number, not the wire's own text (`core/reports.rs:666`, `core/terminal_chart.rs:1396-1399`,
  `core/plc.rs:306-325`, `core/panel_wiring.rs:62-82`). With scope `Connection` they print the connection's
  number.
- **Verification**: `wireno.duplicate_text`, `wireno.net_has_two`, `wireno.shared_by_nets`,
  `wireno.missing` (off by default), `potential.conflict` (two definitions on one net disagree, the error of
  [S1]).
- **Simulation**: node names do not use wire numbers (`core/spice.rs:711-720`); `--short NAME`
  (`core/spice.rs:633-636`) keeps matching net names and also matches a number text.
- **MCP / Link API / CLI**: `madake renumber --mode new|except-manual|all [--sheet ID]...`, with `append` and
  `renumber` kept as aliases (`cli/cli.rs:152-161`); `madake wire-numbers [--duplicates]`; MCP tools
  `set_wire_number`, `set_wire_numbering`, and the renumber tool with the new modes.
- **FreeCAD add-on**: reads numbers only through the netlist; no change beyond the field names.
- **KiCad**: export writes the net's number as a label when the net has no label, as today
  (`core/kicad.rs:825-841`); import still produces labels only (`core/kicad.rs:336-351`).
- **DXF**: export writes one text per net and sheet on the wire number layer (`core/dxf.rs:1286-1323`); import
  attaches a wire number text to the nearest wire (`core/dxf.rs:2080-2098`) and now gives its whole net a
  `Manual` number.

## Staged rollout

1. **Number table.** Format step and migration, with the three states stored from the start; `SetWireNumber`
   on the net; canvas and reports print per net; the three diagnostics. The numbering algorithm is unchanged and
   today's two modes map onto the new ones: append (`core/wire_no.rs:43-55`) is `New`, renumber is `All`.
   Closes the visible half of D8.
2. **States and modes.** Mode `ExceptManual`, `SetWireNumberState` and the interface for `Manual` and `Issued`,
   project-wide reservation. Closes D9 and the rest of D8.
3. **Across sheets.** One number for a labelled net over the project, printed once per sheet. Needs stage 1 of
   the connection spec (one project netlist).
4. **Formats.** `NumberingRule` with tokens and presets; settings dialog designed first, per the project's design workflow.
   - *As built (2026-12-27, stage 2 screen and stage 4):* `NumberingRule` has `format`, `reset` (Project or Sheet),
     `start`, `step`, `exclude`, `unique_in`, `show`; `scope`, `through_terminal`, `PotentialName` and the reset per
     potential wait for stages 5 and 6 (format 39). `RenumberWires.start` 0 or absent means the start of the rule, and
     `RenumberWires.wires` limits a run to the nets of the chosen wires. The sheet number is the position among
     non-variant sheets; row and column are the frame zone of the net's top-left point. `show: EveryWire` applies to the
     canvas, SVG, PDF and DXF; KiCad keeps one label per net. Releasing an issued number makes it Manual. A supply or
     ground name is the list in `supply_net.rs` plus names given by net mark symbols.
5. **Potentials.** `PotentialDef` on labels, `potential.conflict`, `PotentialName` token.
   - *As built (2026-12-27, numbering stage 5):* the potential name is the name of the net label or net mark that
     carries the `potential` attribute (several: first in natural order); a net behind a contact, fuse or breaker keeps
     it. `Token::PotentialName`, `Reset::Potential`, `NetPotential.potential_name` and `Net.potential` exist. On a net
     without a name the element and the fixed text next to it are left out (provisional: the design of the potential
     screen decides). There is still no entry screen. Format 44.
   - *As built (2026-12-27, electrical stage 4):* `PotentialDef` (kind, nominal voltage, pole or phase) and
     `potential.conflict` exist. It is stored as the label attribute `potential`, not as a typed `NetLabel.potential`
     field. This does not block the later stages: the JSON has the fields of `PotentialDef`, and readers use
     `potential::project_potentials`. To change it, add the typed field on `NetLabel` and on net mark symbols with
     one format step that parses the attribute, keeps an unreadable text with a note, and removes the attribute. Left for the numbering stages: a potential name, the `PotentialName` token, `Net.potential` in the
     netlist, the entry screen and the reset per potential. Numbering still takes supply nets from `supply_net.rs`
     names, so `L1`, `N`, `E` and `P10` still count as supplies there; potentials ignore names.
6. **Per connection and terminal behaviour.** Scope `Connection` and `through_terminal: Change`. Needs stage 2
   of the connection spec.
   - *As built (2026-12-27):* `scope` and `through_terminal` (format 45). `through_terminal` acts with scope Net only,
     because connections already end at terminals. With scope Connection a number lives in `ConnectionData.number`;
     a connection without one shows the number of its wires, so saving the rule changes nothing. A run writes the
     data of every connection of the nets it touches; a wire carries a number only when all connections of its net
     have the same one. Nets without a connection are numbered per net; jumpers and internal connections get none;
     variant sheets keep per-net numbering. KiCad writes no label for a connection number. No screen controls yet
     (CLI `madake wire-numbering`, `set_wire_numbering`).
   - *As built (2026-12-27, review of stage 6):* one function decides the number of a connection for the drawing, the
     reports, the queries and the checks: the number on the wires that only this connection uses, else its data, else
     (only while no connection of the net has data) the number of the net. The numbers stay in use after `scope` is set
     back to `Net`. The next run or typed number of that net first moves them to the wires, where the per-net rules
     (state, then order of issue) leave one; an issued number is never lost. Deleting a connection does not pass its
     number to the rest of the net. A typed or issued number of a removed connection stays reserved for it.
     With `through_terminal: Change` a blank wire borrows a number only from its own side of the terminal. Verifying one
     sheet follows the rule of the project. Open: a connection without a stretch of its own (for example the link
     between two sheets that are wired completely) has its number in the reports but not on the drawing.

## Test plan

- Migration: numeric values become `Manual` (decision 3), others `Manual` with the name kept; a net with two values keeps both
  and prints the same one as before; no text changes.
- Commands: setting a number on one wire shows on every wire of the net; duplicate text refused; each command
  and its undo; a run and its undo restore numbers and states exactly.
- Runs: each mode against each state; a run on one sheet does not issue a number used on another sheet;
  excluded ranges are skipped; order of issue is top to bottom, left to right.
- Split and merge: cutting a net reports the part without the anchor and a `New` run numbers only that part;
  joining an `Auto` net to a `Manual` net keeps the manual number; `"9"` and `"10"` are ordered by issue, not as
  strings.
- Formats: each preset on a two-sheet example; counter reset per sheet and per potential.
- Outputs: paper, canvas, wire list and terminal chart show the same number for one net; a labelled net over
  two sheets has one number printed once per sheet.
- DXF import: the number reaches the whole net as `Manual`.

## Decisions for the user

Decided on 2026-12-27: the user approved the redesign; every recommendation below is adopted.

1. **Where the number is stored.** (a) A table in the project, wires point at it (proposed). (b) Keep the text
   on each wire and add a `fixed` flag per wire. Recommendation: (a). (b) keeps the copies that cause D8; every
   output would still have to choose among them.
2. **Default scope.** (a) Per net, one number for the same potential (proposed; the practice in [S16], the
   default of [S6]). (b) Per connection. Recommendation: (a), with (b) as a project setting in stage 6.
3. **Old numeric numbers.** (a) Migrate as `Auto` (a later "except manual" run may replace them).
   (b) Migrate as `Manual` (nothing changes until the user says so; one action "treat all numeric numbers as
   automatic" turns them into `Auto`). Recommendation: (b), because a wrong `Auto` changes numbers that may
   already be printed and a wrong `Manual` costs one click. The migration section above is written for (b).
4. **Split handling.** (a) Report and fix on the next run (proposed). (b) Renumber the cut-off part at once.
   Recommendation: (a); (b) renumbers while a wire is being redrawn.
5. **Duplicate texts.** (a) Refused on entry, allowed with an explicit flag, reported by verification
   (proposed). (b) Only reported. Recommendation: (a).
6. **Line reference numbering.** (a) Use sheet zones as the line reference (proposed). (b) Add ladder line
   references to sheets first. Recommendation: (a); (b) is a drawing feature of its own.
7. **`Issued` state.** (a) Set by a command on demand (proposed). (b) Set automatically when a revision is
   added to a sheet. Recommendation: (a) first; (b) can be added when revision handling is redesigned.

Decided on 2026-12-27, together with the approval of design screen 33:

8. **Named supplies and grounds.** A net named by a supply or ground label (`P24`, `N24`, `PE`) gets no number from a
   run. Drawings and reports print its name where other nets print the number. A number a person types on such a net
   is kept and printed. Numbers that older files already carry on such nets stay until a person removes them.
   - *As built:* only these nets are exempt. A net named by an ordinary signal label (`EMG`) is numbered like any
     other net, in every mode and scope, also when it stays on one sheet.
9. **`All` and manual numbers.** The run "すべて" also replaces `Manual` numbers and never an `Issued` one, as the
   table in section 3 says. Where stage 2 or 3 text or code says otherwise, this table is right.
10. **Wording of the mode `New`.** The dialog says 「未採番のみ」 with the note 「既存の線番を保持します」 (screen 33).
    The old label 「保持する(未採番のみ追加)」 is removed from the interface, the manual and the test cases. The two
    cases in which a run in this mode still changes an `Auto` number (split and merge) are stated in the manual.
11. **Bundled motor starter.** Its 24 V bus is 2 sq instead of 0.75 sq.
    - *As built:* both rails (24V and 0V, from the battery on) are 2 sq, because the return carries the same motor
      current. The return wire of the coil joins the 0V rail before the motor; when it joined after the motor, the
      connection from the battery to the coil was drawn partly at 2 sq and partly at 0.75 sq, and the check rightly
      reported `conn.attribute_conflict`.

## Sources

- [S1] EPLAN Help, "Definition of Potentials and Signals":
  https://www.eplan.help/en-us/infoportal/content/Plattform/2026/Content/htm/potentialbrowsergui_k_prinzippotenziale.htm
- [S2] EPLAN Help, "Connection Numbering: Principle":
  https://www.eplan.help/en-us/infoportal/content/Plattform/2023/Content/htm/wirenumberinggui_k_prinzip.htm
- [S3] EPLAN Help, "Connection Numbering":
  https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/wirenumberinggui_k_start.htm
- [S4] EPLAN Help, "Dialog Designate connections":
  https://eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/wirenumberinggui_d_verbnumbezeichnen.htm
- [S5] EPLAN Help, "Dialog Format: Counter (connection numbering)":
  https://eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/wirenumberinggui_d_formatzaehler.htm
- [S6] Autodesk Help, AutoCAD Electrical, "About Wire Numbers":
  https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-33962B71-757A-45B4-8B69-06E8E2F12EDA.htm
- [S7] Autodesk Help, "About Fixed Wire Numbers":
  https://help.autodesk.com/cloudhelp/2019/ENU/AutoCAD-Electrical/files/GUID-1EE5717A-2D0F-49E0-AC48-A5665252C952.htm
- [S8] Autodesk Help, "Wire Numbers Tab (Project Properties Dialog Box)":
  https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-8395DE54-9DA0-45E6-9791-1B3CADAFDA5D.htm
- [S9] Autodesk Help, "Wire Tagging Dialog Box":
  https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-4104A28D-6112-4DB5-87E4-870817956BF6.htm
- [S10] Autodesk Help, "About Terminals":
  https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-BC5A05B1-2974-4A02-8913-57514FCAB6F8.htm
- [S11] Autodesk Help, "About Signal Arrows":
  https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-BD454148-4281-4D87-B228-9C92C4823657.htm
- [S12] Autodesk Help, "Electrical Audit Dialog Box":
  https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-7CA879C4-035D-4475-9BD9-2299F1A11F98.htm
- [S13] Zuken Alfatech, "基本機能-電気制御CADシステム ACAD-DENKI":
  https://www.alfatech.jp/products/acad-denki/baseFunction.html
- [S14] Public national copy of EN 60204-1 (2006 edition text), clause 13.2:
  https://dnaop.com/html/61446_11.html . The wording of IEC 60204-1:2016 itself was not checked.
- [S15] IEC, "IEC 62491:2008": https://webstore.iec.ch/en/publication/7102
- [S16] JP2008083794A, background section: https://patents.google.com/patent/JP2008083794A/ja
- [S17] Practitioner pages (individual authors, not standards):
  https://syouraibochibochi.com/seigyobann-haisenn-sennbanngougairuriyuu-sennbanngoukimekata-muki-cyuui-hituyou/
  and https://mugifa.com/design/wire-numbering-rules

Not confirmed from a public page, and therefore not relied on: the wire numbering options of SEE Electrical;
ACAD-DENKI's automatic numbering rules beyond [S13]; the text of the withdrawn IEC 60391 on dependent and
independent marking; any JEM or JSIA guidance on wire numbers.
