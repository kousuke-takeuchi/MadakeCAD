# Net sequences (connection model, stage 5)

Spec: `../specs/2026-12-25-connection-model-design.md` (model sections 2 and 3, stage 5). Screen: `design/opendesign/screens/35-connections.html`.

## Model

- `Project.net_sequences: Vec<NetSequence { ends: Vec<EndRef> }>`, file format 42 (additive, empty step).
- Unit of ordering: one drawn group of terminals (wires, junctions, labels, cable cores). Strip sides are separate groups; jumpers are not part of it.
- A stored order applies only when its terminals are exactly the terminals of a group and it contradicts nothing drawn.
  Otherwise the drawing order is used and `conn.sequence_stale` is reported.
- With an applied order the connections are the consecutive pairs; From is the earlier terminal.
- Refused (command) or ignored (table): a one-conductor terminal in the middle; a cable core used by two connections;
  a core, stacked terminals or a wire with its own length whose pair is broken; differing colour, size, part or
  wire number among the drawn wires of the group.
- Default order (no stored order): unchanged, except that a one-conductor terminal is moved to an end of the chain.
- Electrical calculations read the drawn wires; the order itself has no effect on voltage drop.

## Steps

1. Tests first: `tests/net_sequences.rs`, extend the randomized test of `tests/connection_data.rs`.
2. `connection_order.rs` (child of `connection.rs`): matching, limits, routes.
3. `net_sequence.rs`: commands, wire length sync, duplicate, strip level rename, diagnostics, order view.
4. `SetNetSequence` / `RemoveNetSequence` / `RestoreNetSequences`, patch `net_sequences_replaced`, macros.
5. Wire list keeps From/To of an applied order.
6. Tauri, Link API, MCP, CLI, docs (EN/JA).
7. Dialog of screen 35 (order list, move, drag, reset, warnings, errors), store tests for the click path.
8. Manual page, test cases, spec "as built", feature inventory section 11, generated specification.
