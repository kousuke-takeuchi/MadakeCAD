# Device model (design)

Date: 2026-12-25. Status: approved on 2026-12-27, implementation in progress by stage (see `2026-12-25-redesign-order.md`).
Redesign candidate R1 of the full review of 2026-12-25. Review items covered: R1, D3, D4, D5 (pin text part), D14,
D15, U4. Read `2026-12-25-redesign-order.md` first for how this spec relates to the other four.

Path shorthand: `core/` = `src-tauri/crates/madake-core/src/`, `mcp/` = `src-tauri/crates/madake-mcp/src/`,
`cli/` = `src-tauri/crates/madake-cli/src/`. Line numbers are those of commit `73ceb2e`.
Sources `[S1]`... are listed at the end. Examples (`K1`, `RLY-24V`, `=A1+P1-K1`) are invented.

## Problem

There is no device in the data. A device exists only as symbols that happen to carry the same text.

- The model stores one string per symbol: `SymbolInstance.reference: String` and one free text `value` that holds a part number or
  a value such as a resistance (`core/model.rs:1266-1284`). `Project` has no device or part table (`core/model.rs:141-177`).
- Seven places group symbols by that string, each with its own rules: `relay_xref::relay_devices`
  (`core/relay_xref.rs:319-369`), `xref::device_sites` (`core/xref.rs:315-346`), `search::device_tree`
  (`core/search.rs:343-432`), `panel::schematic_devices` (`core/panel.rs:696-722`), the bill of materials
  (`core/reports.rs:183-261`), the duplicate checks in `core/verify.rs:828-868` and `:167-215`, and
  `mate::collect` (`core/mate.rs:63-72`). Some skip layout-comparison sheets (`core/xref.rs:319-321`), most do not.
- Only four relay symbols form a multi-symbol device: `relay_role()` matches `relay_coil`, `relay_contact_no`,
  `relay_contact_nc`, `relay_contact_co` (`core/relay_xref.rs:77-85`). A contactor with main and auxiliary
  contacts, a breaker with an alarm contact, or a push button with contact blocks cannot be expressed. Blocks have
  a separate mechanism (`block_view`, `core/block.rs:46`, `:69-71`).
- **D3**: the bill of materials counts symbols. The group key is `(value, symbol_id)` and every instance adds one
  entry, except that block views and through symbols are grouped by reference first
  (`core/reports.rs:188`, `:218-221`, `:250`), so one relay drawn as a coil and two contacts gives two rows
  and a quantity of three.
- **D4**: contact terminal numbers are not data. The make and break contact symbols have fixed pins `1` / `2`
  (`core/symbol.rs:875-892`); `13-14`, `21-22` are generated from the position of the contact in reading order
  (`core/relay_xref.rs:227-234`, `:254-265`, order at `:360`). Moving a contact renumbers the others, and the wire
  list prints `K1:1` / `K1:2` for every make or break contact (`core/reports.rs:444-448`).
- **D5**: a per-instance terminal number exists only for terminal blocks (`core/terminal_chart.rs:435`,
  `:508-510`), and the wire list and the panel wiring report do not read it (`core/reports.rs:444-448`,
  `core/panel_wiring.rs:63-75`).
- **U4 / D15**: interactive placement numbers per sheet (`src/tools/controller.ts:897-910`), macro insertion
  numbers per project (`core/macros.rs:907-940`), MCP placement does not number at all (`mcp/lib.rs:1620`). The
  engine accepts any reference (`core/command.rs:1952-1954`, `:2052`), and the verification has no project-wide
  duplicate check for ordinary symbols (`core/verify.rs:52-78`).
- **D14**: a layout-comparison sheet copies every symbol with a new id and the same reference
  (`core/variants.rs:75-94`), and the bill of materials reads every sheet (`core/reports.rs:192`).
- Renaming a device drawn as N symbols needs N `UpdateEntity` commands; there is no rename command
  (`core/command.rs:10-293`).
- The parts database has a contact count (`contact_config`, `core/parts.rs:70-73`) and no terminal numbers
  (`core/parts.rs:32-89`).

## How established tools model it

- **EPLAN Electric P8.** A device is a set of functions that share one device tag; a symbol on a page places one
  function; functions may stay unplaced [S1]. One function is the main function and carries the parts; a coil with
  two parts (contactor plus auxiliary block) is the example given [S1][S2]. A part carries function templates with
  the connection point designations, and a drawn contact that disagrees with the template (`13/14` expected,
  `23/24` drawn) is reported [S3]. The tag is built from blocks with fixed signs: `=` higher-level function, `+`
  mounting location, `-` the device itself [S4]. New devices are numbered from a format of identifier, page,
  column, row and counter [S5]. Cross-references between the main function and the others, and the contact image
  at the coil, are derived [S6]. The parts list lists parts, the summarized parts list sums identical parts [S7].
- **AutoCAD Electrical.** A parent symbol carries the tag (`TAG1`), child symbols carry a copy (`TAG2`), and
  catalog data normally sits on the parent; catalog data on a child is counted in the bill of materials [S8]. Pin
  numbers come from a catalog pin list table, per manufacturer and catalog number [S9]. Tags are built from a
  format (`%F%N` sequential, or based on the line reference) [S10]. With the combined installation / location mode
  a tag is read together with those codes, and the same tag in two locations is two devices [S11]. The audit lists
  duplicate component tags and children without a parent [S12].
- **Zuken E3.series.** A database component defines the symbols and pin numbers of a device; unplaced symbols stay
  in the device tree, and a device cannot receive more contacts than the component has [S13].
- **ACAD-DENKI.** Coil and contacts are matched by panel number plus device number; terminal numbers are written
  from the relay model; duplicate coils and too many contacts are checked; a project-wide device list and a batch
  rename exist [S14].
- **Standards.** IEC 81346 gives three aspects with the prefix signs `=` (function), `-` (product) and `+`
  (location) [S15]. The letter codes changed between the 2009 and 2019 editions of IEC 81346-2 (a power contactor
  is class Q, a relay class K), and the older DIN 40719-2 letters are still in use [S15][S16]. Japanese public
  drawings use plain letter symbols without prefix signs (MC, MCCB, ELCB, THR) [S17]. IEC 61082-1 covers the
  detached presentation of one component over several places, with cross-references [S18]. Auxiliary contact
  terminals use two digits, the first for the position and the second for the function (1-2 break, 3-4 make);
  coil terminals are A1 / A2; main poles are 1-2, 3-4, 5-6 [S19][S20].

What the tools share: one tag stands for one device however many symbols draw it, the part supplies the terminal
numbers, and counts and cross-references are derived per device. EPLAN and E3.series hold the device as an object
that symbols refer to; AutoCAD Electrical holds it on the parent symbol with copies on the children.

## Proposed model

### 1. Data

```
Project.devices: BTreeMap<DeviceId, Device>     // DeviceId = Uuid
Project.tag_style: TagStyle                     // Plain (default) | Aspects

Device {
  id: DeviceId,
  tag: DeviceTag,
  tag_fixed: bool,               // true: RenumberDevices leaves the tag alone
  kind: DeviceKind,              // general | relay | contactor | breaker | switch | terminal_strip | connector
                                 // | cable | plc_module | block
  parts: Vec<DevicePart>,        // first entry is the main part; may be empty
  description: String,
  attrs: BTreeMap<String,String>,// device-level attributes that are not typed yet
  functions: Vec<Function>,      // stable order; the part decides it
  content: DeviceContent,        // none | terminal_strip { .. } | cable { .. }; the typed content of strips
                                 // and cables is defined in the connection spec and is `none` until its stages
}
DeviceTag { function: String, location: String, product: String }   // "=", "+", "-" aspects; first two may be empty
DevicePart { part_no: String, quantity: u32 }
Function {
  key: String,                   // unique inside the device, for example "coil", "13-14", "main", "X1:3"
  kind: FunctionKind,            // coil | contact_no | contact_nc | contact_co | main_pole | terminal | pin | whole
  terminals: Vec<String>,        // real terminal numbers in the pin order of the symbol kind
  origin: FunctionOrigin,        // part | manual | generated
}

SymbolInstance.device: Option<DeviceId>         // new
SymbolInstance.function: Option<String>         // new; Function.key. None means "whole"
```

- **The tag is structured, the display is a project choice.** `TagStyle::Plain` prints `product` only (`K1`,
  `MC1`), the Japanese practice [S17]. `TagStyle::Aspects` prints `=function+location-product` and omits empty
  aspects [S4][S15]. The identity of a device is always the triple, so a project can fill in locations later
  without renaming.
- **Uniqueness.** The triple `(function, location, product)` is unique in the project, compared after trimming.
  This is the rule of the combined mode in [S11]. With `Plain` style and empty aspects it reduces to "`K1` exists
  once".
- **`SymbolInstance.reference` stays in the JSON** as a copy of the displayed tag, kept in step by the engine.
  Reasons: the FreeCAD add-on, the DXF and KiCad writers and outside clients read it (`core/dxf.rs:555`,
  `core/kicad.rs:885-887`, `freecad-addon/madakecad_link/linking.py:72`). When a copy in a file disagrees with
  the device, the text on the drawing wins and the device follows it (changed on 2026-12-27; see "Stage 1 as
  built"). This is decision 2 below.
- **Terminal numbers come from the function.** One resolver, `terminal_text(project, instance, pin_key)`, replaces
  `TerminalLabels` (`core/terminal_chart.rs:500-547`), `pin_display` (`core/reports.rs:414-423`) and
  `through_pin_key` (`core/symbol.rs:1763-1771`) as the only way to print a pin. Symbols without a device print
  the pin of the symbol definition, as today.
- **Functions come from the part.** The parts database gets a function template per part (new column
  `functions`, JSON, parts schema 7 to 8; `core/parts.rs:20`). When a part has only `contact_config`
  (`core/parts.rs:70-73`), the template is generated once with the numbering of [S19][S20] (`A1`/`A2`, `13-14`,
  `21-22`, ...) and stored on the device. After that the numbers do not move when a contact is moved, which
  removes the cause of D4. The drawing keeps its own copy, as it does for part data today (`core/parts.rs:1-4`).
- **Placement.** A function is placed by zero or more symbols. Zero is an unplaced function (shown in the device
  navigator, as `search::device_tree` does today, `core/search.rs:290-312`). More than one is allowed only for
  kinds that are views of the same thing: block views (`core/block.rs:69-71`) and mate halves
  (`core/mate.rs:46-48`). Otherwise a second placement is refused.
- **Layout-comparison sheets** keep the device ids of the original symbols when `duplicate_sheet` copies them
  (`core/variants.rs:84-86` gives new entity ids only). Everything derived from devices therefore counts once
  (D14), and placements on sheets with `variant_of` set (`core/model.rs:414`) are ignored by the "one placement"
  rule.
- Other places that name a device by its reference text move to device ids, each in the stage that owns it:
  `Footprint.reference` (`core/model.rs:1223`) and `PlcAssignment.module_ref` (`core/model.rs:293`) in stage 1 of
  this spec (migration step 6); `Cable.reference` (`core/model.rs:1024-1050`) in stage 6 of the connection spec;
  the keys of `SimCase.open_switches` / `overrides` (`core/model.rs:181-194`) in stage 3 of the electrical spec.
  Until its stage, each keeps the text and is resolved through `device_index`. The typed content of terminal
  strips and cables is defined in `2026-12-25-connection-model-design.md`.

### 2. Derived data (no storage)

- Bill of materials: one row per distinct `part_no` over all `Device.parts`, quantity = sum of
  `DevicePart.quantity`, reference cell = sorted tags. Wires, accessories, cables and nameplates are appended as
  today (`core/reports.rs:254-259`). This is the summed list of [S7]; a per-tag list ([S7], "by tag" in
  AutoCAD Electrical) is a second layout of the same rows.
- Cross-references and the contact map: from `Device.functions` and their placements. `relay_devices`,
  `device_sites`, `device_tree` and `schematic_devices` become views of one function,
  `device_index(project) -> DeviceIndex`.
- Checks: `device.tag_duplicate`, `device.function_overplaced`, `device.function_unknown` (a symbol names a key
  the device does not have), `device.part_mismatch` (drawn function kind differs from the part template, the
  check of [S3]), `device.unplaced_main`. The relay checks (`core/relay_xref.rs:844-917`) become special cases.

## File format and migration

One `format_version` step per stage that changes the file (numbers are assigned when each stage merges, because
other work is also raising the version; today it is 29, `core/model.rs:85`).

Prerequisite: the versioned migration chain on raw JSON from `2026-12-25-engine-build-design.md`. Today `migrate`
only raises the number after typed deserialisation (`core/io.rs:134-140`, `:161-170`), which cannot move data.

Migration "devices" (stage 1), per project:

1. Collect symbols by trimmed `reference`, over all sheets, skipping empty references and net marks.
2. A group becomes **one device** when all members are of one compatible kind, by the rules the verification
   already uses (`core/verify.rs:855-859`): relay category, mate halves, block views, one through symbol. Symbols
   on a layout-comparison sheet join the device of their original. The two halves of a mated pair become two
   functions, `plug` and `socket`, of the one device, so their terminals stay distinct ends.
3. Any other group with more than one member becomes **one device per member**, all with the same tag. Such files
   open and work; the check `device.tag_duplicate` lists them. Nothing is renamed silently. (Decision 3.)
4. `Device.parts` = the first non-empty `value` of the group (the rule of `core/panel.rs:696-722` and
   `core/search.rs:378-382`), except for through symbols, whose `value` is a pole number
   (`core/symbol.rs:1763-1771`). The text keeps today's double meaning of part number or value: a resistor with
   `10kΩ` gets that text as its part entry, exactly the key the bill of materials uses today. Telling values
   from part numbers is stage 2 of the electrical spec. `Device.kind` from the symbol category.
5. Relay functions: read `contact_config` from the coil (`core/relay_xref.rs:350-357`), generate the template,
   and assign contacts to functions in today's reading order (`core/relay_xref.rs:360`), so that every existing
   drawing shows the same terminal numbers as before the migration.
6. `Footprint.reference` and `PlcAssignment.module_ref` get the id of the device with that tag beside the text.
   Terminal block symbols become devices of kind `terminal_strip` with `content: none`; their attributes
   (`terminal_numbers`, `jumpers`) stay on the symbol until stage 3 of the connection spec.
7. `tag = { function: "", location: "", product: reference }`; `tag_style = Plain`.

Files without `devices` load through this migration. Newer files are refused by older builds through the version
check that exists (`core/io.rs:145-159`).

## Commands

All through `Engine::execute`, each with an inverse.

| Command | Does | Inverse |
|---|---|---|
| `AddDevice { device }` | Adds a device; refuses a duplicate tag | `RemoveDevice` |
| `RemoveDevice { id }` | Refused while a symbol refers to it | `AddDevice` with the removed device |
| `UpdateDevice { id, tag?, parts?, description?, attrs? }` | Renames or re-parts; updates the `reference` copy of every placement; refuses a duplicate tag | `UpdateDevice` with the old values |
| `SetDeviceFunctions { id, functions }` | Replaces the function list (part change, manual terminal numbers); refuses removing a placed function | the old list |
| `PlaceFunction { entity_id, device_id, function }` | Points a symbol at a function | the previous link |
| `RenumberDevices { scope, rule }` | Renumbers tags by the project rule; skips devices with `tag_fixed` | `UpdateDevice` list |
| `SetTagStyle { style }` | Plain / Aspects | the old style |

Changed commands:

- `AddEntity` with a symbol (`core/command.rs:857-883`): when `device` is set, it is checked. When only
  `reference` is given (old clients, `place_symbol`, macros, imports), the engine attaches the symbol to the device
  with that tag if it has a free compatible function, else creates a device; when both are empty it numbers a new
  device with the project rule. The inverse removes a device it created. Numbering thereby moves from
  `src/tools/controller.ts:897-910` into the engine and is the same for the interface, MCP and macros (U4, D15).
- `UpdateEntity` on a symbol: a changed `reference` is treated as "move this symbol to the device with that tag"
  under the same rule; renaming the device itself is `UpdateDevice`.
- `DeleteEntities`: a device left with no placement is kept when it has a part (it is still bought) and removed
  when it has none; the inverse restores it.
- `RestoreSheet` (`core/command.rs:686-697`) carries the devices its symbols need.
- `RenumberTerminals`, `SetTerminalNumbers` (`core/command.rs:192-207`) are unchanged by this spec. They keep
  writing the symbol attribute until stage 3 of the connection spec moves terminal strips into device content.

Patches: `DeviceUpserted { device }`, `DeviceRemoved { id }`, `TagStyleChanged`; not whole-table replacement.

## Effects

- **Netlist** (`core/netlist.rs:76-86`): `NetPin` gains `device_id`, `function` and the resolved terminal text;
  `reference` and `pin` stay.
- **Reports**: bill of materials per device (D3); every report prints terminals through the resolver (D4, D5).
  The From-To side is in the connection spec.
- **Verification**: the checks above; `erc.duplicate_reference` (`core/verify.rs:862-863`) is replaced by
  `device.tag_duplicate` over the project.
- **Simulation**: study cases name devices by id; the electrical data of a device is in
  `2026-12-25-electrical-model-design.md`.
- **MCP**: new tools `list_devices`, `rename_device`, `set_device_part`; `place_symbol` accepts `device` and
  `function` and returns the tag given (`mcp/lib.rs:1602-1620`); `get_pins` and `connect_pins` keep `REF.PIN`
  and also accept the real terminal number (`mcp/lib.rs:1671-1695`).
- **Link API**: `GET /api/v1/devices` (`mcp/link_api.rs:951-956`) returns stored devices instead of a derived
  tree; the shape gains ids. `GET /api/v1/project` includes `devices`.
- **CLI**: `madake devices [--unplaced]`, `madake rename <tag> <new tag>`; `sim --open K1` keeps working by tag
  (`cli/cli.rs:55-70`).
- **FreeCAD add-on**: `mech_links` are keyed by entity id today (`core/model.rs:217-232`,
  `core/command.rs:1227`), and the add-on lists one row per symbol (`linking.py:57-79`), so a relay with three
  symbols can be linked three times. Proposed: a link to a part is keyed by `DeviceId`; a link to a wire keeps
  its key until the connection spec changes it. `madake_id` on the FreeCAD object (`panel.py:43`, `:307-311`)
  then holds a device id. For one release the engine accepts both and maps an entity id to its device.
  (Decision 5.)
- **KiCad** (`core/kicad.rs:879`, `:885-894`, `:381-480`): export stays one symbol per instance with the same
  `Reference`; import reads `unit` and makes one device per reference. Round-tripping hidden properties is a
  separate defect (only the block attributes are read back, `core/kicad.rs:446-476`) and stays out of this spec.
- **DXF** (`core/dxf.rs:553-584`, `:1994-2011`): export writes `TAG1` on the symbol of the main function and
  `TAG2` on the others, the convention of [S8]; `TERMnn` carries real terminal numbers; import treats `TAG2` as a
  placement of the device named by it.

## Staged rollout

Every stage ends with all checks green and a usable application.

1. **Device table.** Format step, migration, `device` / `function` on symbols, `reference` kept in step,
   `device_index`. Reports unchanged. Old clients work through the `AddEntity` rule.
2. **Tags.** Project-wide numbering in the engine, `UpdateDevice`, `RenumberDevices`, `device.tag_duplicate`,
   rename in the properties panel. Closes U4 and D15.
3. **Functions and terminals.** Part function templates, the resolver in netlist, wire list, panel wiring,
   terminal chart, DXF. Closes D4 and the pin part of D5.
4. **Derived outputs.** Bill of materials per device, contact map and cross-references from devices,
   multi-symbol kinds beyond relays (contactor, breaker with auxiliary contact, push button with blocks).
   Closes D3 and D14.
5. **Aspects.** `TagStyle::Aspects`, location and function fields in the interface, tag format in numbering.
6. **Outside.** `mech_links` by device, add-on update, KiCad `unit`, DXF `TAG2`.

Stage 1 as built (`docs/superpowers/plans/2026-12-27-device-table.md`): migration step 5 (relay function templates)
is done in stage 3, when the terminal numbers are first read from the functions; renaming every symbol of a device
renames the device; new edits do not refuse a duplicate tag before stage 2.

Stage 2 as built (`docs/superpowers/plans/2026-12-27-device-tags.md`):

- Only devices with a symbol on a real (not comparison) sheet hold a tag. A device left without symbols does not block it.
- An edit is refused when it would give any tag one more device than it had. Old duplicates can still be edited and
  resolved. Restoring edits (undo) are not checked.
- A symbol added with an empty reference is numbered over the project. A template or macro whose references are used is
  renumbered on insertion.
- A rename also updates footprints, PLC rows, `mates_with` and study cases, for a tag held by one device.
- An agent turn is not reverted when a later edit gave the old reference to another device (`RevertConflict`).
- A device drawn by one symbol has no "変更の対象" row. Giving it the reference of a device it can share (a placed
  contact and its coil) moves the symbol there; the interface sends `MoveToDevice`.
- `UpdateDevice` with new parts writes the part number only on symbols that carried the old one.
- Moving one symbol to another device is its own command, `MoveToDevice`, which refuses a full device.
- `renumber_plan` gives the preview to the dialog (Tauri `renumber_preview`, `POST /api/v1/devices/renumber-preview`).
- Not built: the MCP tools `list_devices`, `rename_device`, `set_device_part` (agents use `execute_commands`).

Stage 4 as built (same plan):

- One reference is one device since stage 2, so the contact map and cross-references that group by reference are
  grouped by device. Drawings from older files with duplicates keep the previous display.
- A contactor was already one device. New kinds: a breaker with coil-less auxiliary contacts (no `erc.orphan_contact`;
  no terminal numbers for the contacts), and push button symbols where one carries `contact_config`.
- The bill of materials counts a relay, contactor, breaker or switch once per reference, or once per coil or body in
  an old duplicate (each with its own part number), and lists the further `Device.parts` of every kind of device with
  their quantities.

Three rules were settled in the review of stage 1:

- **Load.** The engine never writes a file in which a reference and its device disagree, so a disagreement was made
  outside (script, hand edit). The first draft restored the reference from the device, which would undo a rename on
  the printed drawing without a word. The reference wins instead, under the rule of `UpdateEntity`: all symbols of the
  device changed to one text means the device was renamed (id and parts stay), otherwise the changed symbols move.
- **Mixed groups (step 3).** Symbols with one reference are first split by kind, then step 2 applies to each kind. A
  relay stays one device beside an unrelated symbol that also says `K1`; without this, step 5 could not keep its
  terminal numbers. Two coils with one reference still leave one device per symbol, because the contacts cannot be
  assigned.
- **Joining later.** When an edit or a load removes what kept devices with one tag apart (the second coil is renamed,
  the user's symbol definitions are found, a later stage lets more kinds share), they become one device. Undo splits
  them again. A device with content that symbols cannot give (description, attributes, manual functions, fixed tag)
  is never dropped by this.

Stage 3 as built (`docs/superpowers/plans/2026-12-27-device-functions.md`):

- A terminal number comes only from data: manual functions, the part's terminal definition (`function_template`), or
  `contact_config`. A device with none of them keeps the symbol pin names and the reading-order contact map. This
  replaces decision 7 (generated two-digit numbers for parts without a configuration).
- A symbol beyond what the part has gets no function and no number (`device.function_unassigned`, or
  `erc.contact_overflow`).
- Format 37. Opening an older file changes printed numbers (the wire list, terminal chart, panel wiring and exports
  print `K1:13` where they printed `K1:1`), so the step is marked `changes_meaning`: the old file stays as
  `.v36.mdkproj.bak`, and `Patch.notes` names the relays when the file is opened. The contact table keeps its numbers.
  Only contacts beyond the configuration change there: they had a number the part does not have and now show a dash.
- A number made from `contact_config` has the origin `generated`. `device.generated_terminals` (info, one per device)
  names it in the verification, because many real parts, socket relays for example, use other numbers.
- A terminal definition with a repeated terminal is refused, so two contacts can never print the same number.
- `connect_pins` refuses `K1.1` when `1` is the printed terminal of one pin and the symbol pin of another.
- KiCad and DXF files carry the attributes and the function key, so an export read back prints the same numbers.
- Changing the part number drops the terminal definition of the old part, even when the old part is not registered.
- Moving a contact to another function has a command (`place_function`) and no screen yet.

The interface work of stages 2, 4 and 5 is designed before it is built, as the project's design workflow
requires.

Stage 5 as built (format 44, screen 36):

- `SymbolInstance.reference` is the displayed tag. `SetTagStyle { style, prefix_set }` rewrites it, with the
  footprint, PLC, mate and study-case texts, in one step.
- Plain style with one reference in two locations: every output (reports, netlist, lists, search, checks,
  SVG/PDF, DXF, KiCad, Link API, MCP and pin tools) reads a view where those devices carry `+MP1-K1`
  (`device_view::distinct_view`, applied by `Snapshot::view`). Only the stored drawing and the canvas show `K1`,
  with the warning of screen 36. A project without function and location is never copied or changed.
- Such a name is read back in the plain style when it names a device (`device_table::read_tag`).
- A bare reference that several devices share means the device with the function and location the symbol had, then
  the one without function and location, never an arbitrary one. A new symbol becomes a device without function
  and location; `MoveToDevice` without `aspects` is refused.
- Copies (sheet, paste) keep the function and location of the original.
- Panel parts, PLC tables, `mates_with` and study cases hold text. When their device stops being unique the text
  becomes `+MP1-K1`, and returns to `K1` when it is unique again (`device_view::settle_names`, undone with the edit).
- Import does not split `=A1+MP1-K1` from DXF or KiCad: the whole text is the reference.
- Prefix sets: MadakeCAD standard and Japanese practice. The IEC 81346-2:2019 set is not built (only two of its
  letters are recorded in the repository).
- Cables keep their own reference without aspects.

Stage 6 as built:

- `mech_links[].entity_id` holds the device id for parts and the wire id for wires. A symbol id is accepted and
  mapped. Migration 44 keeps one link per device and reports the dropped objects.
- `NetPin` did not gain `device_id`; the add-on maps a symbol to its device from the project snapshot.
- DXF writes `TAG2` on every symbol of a device except the coil (or the first non-contact symbol).
- KiCad import marks the units of one part (`kicad_unit`) so they share one device. Export is unchanged.

## Test plan

Each test carries its two specification sentences.

- Migration: a file of format 29 with a coil and three contacts on two sheets gives one device and the same
  terminal numbers as before; two unrelated `R1` on two sheets give two devices and one diagnostic; a
  layout-comparison sheet adds no device; a file with terminal numbers keeps them; an empty reference gives no
  device.
- Engine: every new command and its undo; duplicate tag refused; placing a function twice refused except for
  views and mate halves; deleting the last symbol of a device with and without a part; `AddEntity` by reference
  attaches or creates; redo gives the same device ids.
- Numbering: second sheet continues the count; macro insertion and interactive placement give the same next tag.
- Resolver: wire list and panel wiring print `K1:13`, not `K1:1`; a renumbered terminal block prints the new
  number in every report.
- Bill of materials: coil plus contacts is quantity 1; a contactor with an auxiliary block lists two parts;
  comparison sheets do not change counts.
- Link API, MCP, CLI: list, rename, place by device; old `place_symbol` calls still work.
- FreeCAD add-on (pure Python part): one row per device; an old link by entity id resolves.
- Vitest: device navigator, rename, unplaced functions, tag style switch.

## Decisions for the user

Decided on 2026-12-27: the user approved the redesign; every recommendation below is adopted.

1. **Where the device lives.** (a) A stored table in the project, symbols refer to it (proposed). (b) Keep
   deriving from strings and add a rename command and stricter checks. Recommendation: (a). (b) cannot hold a
   part with terminal numbers or an unplaced function, and leaves seven groupings.
2. **`reference` on the symbol.** (a) Keep it in the file as an engine-maintained copy (proposed). (b) Remove it
   from the file and add it only in the JSON sent to clients. (c) Remove it everywhere. Recommendation: (a) now,
   (b) after the add-on and exporters read devices; (c) breaks every outside client at once.
3. **Old files with the same reference on unrelated symbols.** (a) Keep as separate devices with the same tag and
   report them (proposed). (b) Rename automatically (`R1`, `R1_2`). (c) Merge into one device. Recommendation:
   (a). (b) changes printed drawings without being asked; (c) changes counts.
4. **Uniqueness for new edits.** (a) The engine refuses a duplicate tag (proposed). (b) The engine accepts it and
   the verification reports it. Recommendation: (a), with (b) only for migrated duplicates.
5. **FreeCAD link key.** (a) Device id for parts, with one release accepting both (proposed). (b) Keep entity
   ids and let the add-on group by device. Recommendation: (a); the 3D object is the device, not one of its
   symbols.
6. **Default tag letters.** (a) Keep today's prefixes from the symbol library (`K`, `F`, ...). (b) Offer a
   Japanese set (MC, CR, MCCB, ...) and an IEC 81346-2 set as project presets. Recommendation: (b) in stage 5,
   with (a) as the default until then. The letters of the 2009 and 2019 editions differ [S15], so a preset must
   name its edition.
7. **Default terminal numbers when the part has none.** (a) Generate by the two-digit rule [S19][S20]
   (proposed). (b) Leave empty and report. Recommendation: (a), with `origin: generated` so that a later part
   assignment may replace them.

## Sources

- [S1] EPLAN Help, "Structure of Devices in EPLAN":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2.9/Content/htm/xfctdefbrowsergui_k_betriebsmittel.htm
- [S2] EPLAN Help, "Functions: Principle":
  https://eplan.help/en-us/Infoportal/Content/Plattform/2.9/Content/htm/xfctdefbrowsergui_k_prinzip.htm
- [S3] EPLAN Help, "Tab Function templates":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2026/Content/htm/articlesgui_r_funktionsschablone.htm
- [S4] EPLAN Help, "Structure of the device tag":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2.9/Content/htm/devicetaggui_k_aufbauvonbm.htm
- [S5] EPLAN Help, "Online Numbering Format":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2022/Content/htm/numerationgui_k_format.htm
- [S6] EPLAN Help, "Cross-references: Cross-reference Types":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2022/Content/htm/xessettingsgui_k_querverweisarten.htm
- [S7] EPLAN Help, "Overview Reports":
  https://www.eplan.help/en-us/Infoportal/Content/Plattform/2.9/Content/htm/formgeneratorgui_k_auswertungsuebersicht.htm
- [S8] Autodesk Help, AutoCAD Electrical, "About Schematic Attributes":
  https://help.autodesk.com/cloudhelp/2022/ENU/AutoCAD-Electrical/files/GUID-A42DA038-B1AB-4401-BD71-BC7A683D8DF7.htm
- [S9] Autodesk Help, "About the Catalog Database Structure":
  https://help.autodesk.com/cloudhelp/2024/ENU/AutoCAD-Electrical/files/GUID-EB444995-30FB-4814-B41A-3BA8DDDD02D8.htm
- [S10] Autodesk Help, "About Replaceable Parameters":
  https://help.autodesk.com/cloudhelp/2022/ENU/AutoCAD-Electrical/files/GUID-8F803D63-4390-4617-BC71-F68AE7545D97.htm
- [S11] Autodesk Help, "About Configuring Projects for IEC or Other Drawing Standards":
  https://help.autodesk.com/cloudhelp/2022/ENU/AutoCAD-Electrical/files/GUID-0FA2F296-70AE-4BFF-A9B6-5686CAB5B3E8.htm
- [S12] Autodesk Help, "Electrical Audit Dialog Box":
  https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-Electrical/files/GUID-7CA879C4-035D-4475-9BD9-2299F1A11F98.htm
- [S13] Zuken, "First Steps: Getting Acquainted with E3.series":
  https://www.zuken.com/doc/e3/series/en/Content/quicktour_e.pdf
- [S14] Zuken Alfatech, "基本機能-電気制御CADシステム ACAD-DENKI":
  https://www.alfatech.jp/products/acad-denki/baseFunction.html
- [S15] Wikipedia (German), "EN IEC 81346": https://de.wikipedia.org/wiki/EN_IEC_81346 ; Wikipedia, "IEC 81346":
  https://en.wikipedia.org/wiki/IEC_81346
- [S16] Wikipedia (German), "DIN 40719-2": https://de.wikipedia.org/wiki/DIN_40719-2
- [S17] 国土交通省, "公共建築設備工事標準図(電気設備工事編)": https://www.mlit.go.jp/common/001061184.pdf
- [S18] IEC 61082-1:2014 preview (contents: 5.8 cross-references, 7.4.3 attached and detached presentation):
  https://assets.vde-verlag.de/iec-normen/preview-pdf/info_iec61082-1%7Bed3.0%7Db.pdf
- [S19] Wikipedia (German), "Schütz (Schalter)": https://de.wikipedia.org/wiki/Sch%C3%BCtz_(Schalter)
- [S20] "Standard Terminal Markings and Contact Designation on ship electrical system" (cites DIN EN 50005):
  https://electrotechnical-officer.com/standard-terminal-markings-and-contact-designation-on-ship-electrical-system

Not confirmed from a public page, and therefore not relied on: the normative text of IEC 81346-1 on multi-level
designations, of IEC 61082-1 on when cross-references are required, of JEM 1115, and of a JIS clause for the
contact function digits; SEE Electrical's device model.
