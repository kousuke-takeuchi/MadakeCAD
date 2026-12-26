# Connection table (connection model, stage 2)

Spec: `docs/superpowers/specs/2026-12-25-connection-model-design.md`. No file format change, no new screen.

## Goal

One derived From-To table (`madake-base/src/connection.rs`, net layer). The wire list, terminal chart, PLC report
and panel wiring read it; their own end resolution is deleted.

## Rules

- A terminal is one connection point of a symbol pin. A symbol pin with two points (terminal strip, inline
  contact) is two ends; the table does not chain through them.
- The same terminal drawn twice is one end when device, function and terminal agree (relay coils and contacts are
  never merged, because every contact symbol numbers its pins alike until device stage 3).
- Terminals joined by drawn wires, junctions, labels and marks across sheets and cable cores form one group. A
  group of n terminals gives n-1 connections.
- Order: depth-first along the drawn wires from the first terminal in reading order (sheet, top, left). At a
  branch point the straight continuation is walked first. Each newly reached terminal is connected to the first
  terminal found walking back towards the previously reached one.
- Jumpers and pins placed on each other are connections of their own and are not wires.
- Drawn wires are exhausted before a label or mark is followed, so few connections cross sheets.
- Each stretch of the path belongs to the first connection that uses it, and wire data comes from those stretches. When
  the values differ, a value that also appears on a later connection using the same stretch is left out, so no drawn
  value is lost.
- A cable core has two ends: the same core is never on two connections.
- Mated connectors get one `Internal` connection per pole. The nets stay separate and no report prints it.
- Nothing depends on entity ids: wires, cables and pins are put in order by position and text.
- Wire data comes from the wires on the path. Different values are all printed and reported as the
  warning `conn.attribute_conflict`. A drawn length is used only when the path is exactly one whole drawn wire.
- A drawn wire or core on no connection is listed as an open wire.

## Steps

1. Table tests, then `connection.rs`.
2. Wire list reads the table; delete the end resolution of `reports.rs`.
3. Terminal chart, PLC report and panel wiring read the table; delete `pin_connections` and helpers.
4. Diagnostics `conn.attribute_conflict` and `erc.port_contact_by_label`.
5. Measure the large drawing, compare the demo reports, manual, test cases, documents, specification.
