# Survey: where texts go on vertical circuits

Date: 2026-12-28 · Japanese: [2026-12-28-label-placement.ja.md](2026-12-28-label-placement.ja.md)

## Purpose

In a vertical main circuit (three wires 5 mm apart) the wires ran through the reference and the part number of a symbol,
and the wire notes and wire numbers of neighbouring wires lay on each other. This note records what public sources say
about the place of these texts, and the rule that MadakeCAD uses since then. Texts are paraphrased and no figure is copied.

- "not confirmed" means that no source that we could read states the fact. It does not mean that the fact is false.

## Sources

| No. | Source | How far it was read |
|---|---|---|
| 1 | [JIS C 1082-1:1999](https://kikakurui.com/c1/C1082-1-1999-01.html) | Text read in a third-party copy. An old edition: whether the current edition says the same is not confirmed |
| 2 | IEC 61082-1 | Table of contents only. The rules are not confirmed |
| 3 | [AutoCAD Electrical help: drawing properties, Wire Numbers tab](https://help.autodesk.com/view/ACAD_E/2024/ENU/?guid=GUID-564FB354-2F98-490C-8626-69B6E6CAFE58) | Read |
| 4 | [AutoCAD Electrical help: moving wire numbers](https://help.autodesk.com/view/ACAD_E/2024/ENU/?guid=GUID-F22D5B3E-3D2F-41DB-8632-E0F81B6A70D1) | Read |
| 5 | AutoCAD Electrical help: schematic attributes (GUID-A42DA038-B1AB-4401-BD71-BC7A683D8DF7) | Read. The side of a tag on a vertical wire is not stated |
| 6 | EPLAN help 2022: property arrangements of a symbol (devicetaggui, eigschanordnungen) | Read. The side for a vertical circuit is not stated |
| 7 | SOLIDWORKS Electrical help | Search excerpts only. Not confirmed |
| 8 | [ECEE, first-class electrician, example 7](https://www.shiken.or.jp/construction/upload/pex07.pdf) | Page 1, a vertical main circuit |

## What the sources say

| Question | Finding | Source |
|---|---|---|
| Designation of a part | As level as possible. Above the symbol when the lines are horizontal, on the left when they are vertical | 1 (4.7.2) |
| Data of a part | Next to the symbol, below the designation | 1 (4.8.3) |
| Identification of a line | Above a horizontal line, left of a vertical line, near the middle | 1 (4.4.5) |
| Text on lines | Data must not touch or cross the line. Without room it goes farther away, with a leader | 1 (4.8.4) |
| Direction of text | Readable from the bottom or from the right edge of the sheet, no other direction | 1 (4.1.5) |
| Wire numbers in a program | Above, below or in the line, in the middle or at a fixed distance. They can be slid along the wire and flipped to its other side | 3, 4 |
| Texts of a symbol in a program | Several arrangements per symbol, and the user's own arrangement | 6 |
| Practice in Japan | Letters of three-pole parts mostly on the right, on the left where the right is crowded | 8 |
| One note of size and colour for several parallel wires | Not confirmed in any source | - |
| Automatic avoiding of wires by a program | Not confirmed in any source, apart from leaders where a number does not fit (3) | 3 |

## Decisions

1. **A text stays where it was as long as nothing crosses it.** A position set by the user, a name written inside the
   outline and a text slot of the symbol are never moved.
2. **Text block of a symbol: left, then right, then below.** Left comes from source 1. Source 8 shows that right is also
   usual, so right is second. The reference, the part number and the function label move together, in the same order.
3. **Wire number and wire note: along the same segment, then other segments, then the other side.** This is what the
   user would do by hand with the commands of source 4.
4. **Close vertical wires: the text is turned to run along its wire, readable from the right.** Source 1 (4.1.5) allows
   this direction. The number stays on the left and the note on the right, which is the horizontal arrangement turned by
   90 degrees.
5. **One note never stands for several wires.** No source confirms this, and a merged note would leave out information.
6. **No leaders.** They would add lines to the crowded part of the drawing.
7. **Nothing is left out.** A text without any free place is drawn at its former place. A wire number or note that this
   text would cover moves instead, if its own wire has free room.
   Before that, one text near a note without a free place may give way, if both then have a free place. The text that
   gives way turns along its wire first and stays on its own side of the wire: two numbers in the same gap between two
   wires could not be told apart.
8. **Tables and names are never covered by a moved text:** title block, revision table, wire legend, names of cables and
   harnesses, destinations of net tags and terminal jumpers. Cable lines, harness outlines, drawn shapes, jumper bars and
   the frame line are avoided while there is another place. A wire number or note leaves its usual place because of them,
   the text block of a symbol moves only for a wire.

## Limits

- Between wires 2.5 mm apart, a text of the default height (2.0 mm for notes, 2.5 mm for numbers) does not fit in any direction. A smaller
  annotation text height of the sheet helps.
- A turned text needs a segment about as long as the text itself. The note of the middle wire below a contactor whose wire is
  7.5 mm long, for example, still lies across the neighbouring wire.
- On short wires 5 mm apart (15 mm, for example at a terminal strip) the number and the note of neighbouring wires do not
  fit beside each other and still overlap.
