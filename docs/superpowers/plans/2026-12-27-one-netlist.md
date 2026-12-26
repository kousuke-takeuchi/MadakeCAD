# One netlist (connection model, stage 1)

Spec: `docs/superpowers/specs/2026-12-25-connection-model-design.md`, "Staged rollout" stage 1. No file format change.

## Found before the change

- Jumpers, run cables and the pin-on-wire test were already in the per-sheet netlist (fix sessions).
- The project netlist was joined in three places with three rules: `xref::extract_netlist_project` (labels on wires only), `verify::joined_nets` (also labels on pins) and the wire list's label index. A label on a terminal that no wire reaches (another sheet, a jumpered terminal) was missed by the cross-reference table, the wire list, the project label and wire-number checks, the port label warning and drafting.

## Design

- `netlist::sheet_netlist` returns the sheet nets, the names of each net and the pins that only have a label.
- `netlist::join_sheets` is the only join across sheets. `extract_netlist_project`, `flat_nets` (electrical check) and the wire list use it.
- Per-sheet netlists are the sheet members of the project netlist.
- "On this terminal": `on_wire` for wires, `same_point` for points, `CoreEnd` assignment for run cable cores.
- Terminals that only share a label join too, on one sheet or across sheets, when there are two or more of them and at least one belongs to a device. A lone label and power marks without a device form no net; terminals joined by a jumper count as one.
- The project check takes "connected" from the project netlist, so a terminal joined by a label to another sheet is not reported as unconnected.
- `conn::end_ref` is the one place that names the terminal of an end (stage 2 and device stage 3 replace it).

## Left for stage 2

- End resolution of the wire list (`resolve_endpoint`, `joint_end`), one row per drawn wire.
- `pin_connections` (terminal chart, PLC report, panel wiring): what is at the far end of each conductor.

## Left for the electrical stage 3

- `spice.rs` builds its own node graph for the simulation deck.
