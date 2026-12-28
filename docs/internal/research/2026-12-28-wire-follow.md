# Wires that follow a moved part

Date: 2026-12-28 · Japanese: [2026-12-28-wire-follow.ja.md](2026-12-28-wire-follow.ja.md)

## Purpose

When a part was moved sideways, all wires of a bundle got their sideways piece at the same height, so three phases lay on
one line. This note records how established products treat wires during a move, and the rule that MadakeCAD uses.

How to read it:

- "read" means the page was opened and read. "search excerpt" means only the excerpt shown by a search engine was read.
- "not confirmed" means no source that we read states the fact. It does not mean the fact is false.

## Other products

| Product | What the source says | Source |
|---|---|---|
| AutoCAD Electrical | *Scoot* slides a part along its connected wires, and the wires stay attached. Picking a wire segment moves the whole rung. A part held by wires at right angles does not scoot. *Align* adjusts the connected wires. *Move Component* breaks the wires, reconnects them at the new place and closes the old gap. What happens when moved wires would overlap is not confirmed. | [About Manipulating Components](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Electrical/files/GUID-0DDFCF6F-0525-418B-B58E-D578610F506C.htm) (read) |
| AutoCAD Electrical | *Stretch Wire* extends a wire end to the nearest connection. | [To Work With Manipulating Wires](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-E0D01568-B099-412C-A21F-476ECF35C58F.htm) (search excerpt) |
| EPLAN | With *Smart connect* the connections are kept while a part moves, and the autoconnect lines are drawn again when the mouse button is released. If there is too little space, cut and paste gives interruption points. Whether angle symbols are inserted is not confirmed. | [Smart connect](https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/connectionbrowsergui_h_smartconnecting.htm) (read) |
| EPLAN | Autoconnect lines run between connection points that face each other horizontally or vertically. Connection symbols shape the path. | [Autoconnecting](https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/Glossary_o_autoconnecting.htm) (search excerpt) |
| KiCad | *Drag* keeps the wires attached, *Move* does not. Wires can be limited to 90 degrees. Only ends connect; a crossing does not. How parallel wires are bent during a drag is not confirmed. | [Schematic editor 9.0](https://docs.kicad.org/9.0/en/eeschema/eeschema.html) (first part read) |
| KiCad | Users report that a dragged wire creates unwanted junction dots when it comes to lie on other wires. | [Issue 16364](https://gitlab.com/kicad/code/kicad/-/issues/16364), [Issue 16834](https://gitlab.com/kicad/code/kicad/-/issues/16834) (search excerpts) |
| SOLIDWORKS Electrical | *Stretch* keeps the wires attached, *Move* detaches them. New corners and overlaps are not confirmed. | [Stretch vs. Move, Hawkridge Systems](https://hawkridgesys.com/blog/solidworks-electrical-stretch-vs-move-commands) (read, third party) |

What we take from this:

- Keeping the connection during a move is the normal behaviour, and it was already ours.
- No source describes how several parallel wires share the space. The rule below is our own.
- Moving must never create a connection by accident.

## The rule

The wires are followed one part side at a time (one bundle: wires that leave the same side of the same part).

1. **Keep what is good.** The first shape is the old one: an existing corner slides, a straight wire gets one jog. It is
   used as it is when it is *clean*: it touches no pin, dot, label or wire end of another net, lies on no wire of another
   net, runs at least 2.5 mm beside parallel wires of other nets, adds no crossing inside the bundle, does not enter a pin
   from inside the part and does not run over a part.
2. **Shift on the grid.** Otherwise the jog is shifted in steps of 2.5 mm. If that is not enough, a sidestep near an end or
   a path around the part is tried. The shape with the lowest cost wins. The wires are placed from the middle of the bundle
   outward, then packed from one side and from the other. The first order that makes every wire clean is taken. This gives
   a nested staircase whose direction follows the direction of the move.
3. **No room.** The least harmful shape is taken. Touching another net costs most, so wires stay on top of each other
   rather than get connected. A detour is at most 30 mm plus the size of the part longer than the first shape. If every
   right-angled shape would touch another net, a slanted line is used.
   Verification reports an overlap as `erc.wire_overlap`.

What moves as it is, before any wire is bent:

- A wire whose two ends are on pins of the moved parts, and the wires, dots and labels that branch from it. If a pin of a
  part that stays lies on its middle (a connector contact), the wire is stretched instead.
- A group of wires that joins only pins of the moved parts, for example the star point below a contactor. The group stays
  where it is, and its wires are stretched, if anything else is joined to it or if it would touch another net after the move.
- A net label placed directly on a moved pin, when nothing else is connected there.
- A selected wire, dot or label. If it is joined to something that stays and a part is selected with it, it is treated as
  if it were not selected, so that a selection window does not tear a wire off a rail. Without following (Alt), or when no
  part is selected, it moves as it is.

A wire that moves as it is and would touch a pin, dot or wire end of another net is bent by the rules above, with both ends
kept. A selected dot, or the end of a selected wire, that is put on another wire connects to it, like the pin of a part.

Loops and spurs that the move created are removed, so moving there and back gives the old shape in most cases. A dot that
marked a branch is removed when the branch is gone. The search stops after 40,000 shapes for one move. This is a count and
not a time, so every machine gives the same result.

## Where it is implemented

| Place | Used by |
|---|---|
| `src/tools/connectedTransform.ts`, `src/tools/wireLanes.ts` | Preview while dragging, drop, arrow keys, rotation, mirroring, rotation in the properties panel |
| `src-tauri/crates/madake-base/src/transform.rs`, `wire_lanes.rs` | `transform_entities`: MCP, Link API, `madake exec` |

The two are twins. `wire_follow_cases.json` in the tests of `madake-core` holds the expected shapes, and the tests of both
sides read it. Arranging a sheet (`arrange`) routes all wires with its own router and does not use this rule.
