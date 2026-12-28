# Symbol survey for the tutorial circuits

Date: 2026-12-28 · Japanese: [2026-12-28-tutorial-symbols.ja.md](2026-12-28-tutorial-symbols.ja.md)

## Purpose

The ten tutorial circuits need symbols that the bundled library lacks. This note records what public sources show about
those symbols. The proposal is `design/opendesign/screens/47-tutorial-symbols.html`. (The survey for screens 43 to 47
ended without a screen 47, so the number was free.) No figure is copied. All drawings in the proposal are our own.

How to read it:

- A link without a mark points to a document that was opened and read, including its figures.
- "not confirmed" means no source that we read states the fact. It does not mean the fact is false.
- A symbol number is written only where a source that we read prints it.

## What the library already has

None of the requested symbols exists. These parts are reused:

| Existing | Reused for |
|---|---|
| `relay_coil` | Timer coils, solenoid valve coil |
| `relay_contact_no`, `relay_contact_nc`, `relay_contact_co` | Timed contacts, overload contacts |
| `contactor_3p` (pole pitch 5 mm, pins 1 to 6) | Three-pole heater element |
| `motor_3ph` | Six-terminal motor |
| `limit_switch_no` (height of the operator) | Height of the delay mark |

## Sources

| No. | Source | What it is |
|---|---|---|
| 1 | [Siemens CM1N0113E, Graphic symbols for electrical circuit diagrams, 12.1998](https://sid.siemens.com/api/khub/documents/0smJ7zZTZZLKfZax7_FT0Q/content) | Maker's table with IEC numbers and drawings |
| 2 | [Mitsubishi Electric FA e-learning, extract of JIS C 0617](https://www.mitsubishielectric.co.jp/fa/ssl/learn/el/eln/course/fa_0131/cha_0/pdf/00000000_01.pdf) | Maker's training document |
| 3 | [MLIT standard drawings for public buildings, electrical work](https://www.mlit.go.jp/common/001061184.pdf) | Government standard drawings |
| 4 | [ECEE, first-class electrician, example 7](https://www.shiken.or.jp/construction/upload/pex07.pdf) | Public examination, star-delta starter diagram |
| 5 | [JSA preview of JIS C 0617-7:2024](https://webdesk.jsa.or.jp/preview/pre_jis_c_00617_007_000_2024_j_ed10_ch.pdf) | Standard body, table of contents only |
| 6 | [JIS C 0617-7:2011](https://kikakurui.com/c0/C0617-7-2011-01.html) and [JIS C 0617-6:2011](https://kikakurui.com/c0/C0617-6-2011-01.html) | Third-party copies of the text. The symbol numbers are not in the text |
| 7 | [ABB CT-C time relays 1SVC 500 020 M1001](https://docs.rs-online.com/5f8f/A700000016172584.pdf) | Maker's instructions with a star-delta circuit |
| 8 | [ABB E200DU overload relay 2CDC107020M5502](https://library.e.abb.com/public/16c522007cfd451790e038346d11a505/2CDC107020M5502_a.pdf) | Maker's instructions |
| 9 | [Siemens 1LG0 motor manual, page 8](https://www.manualslib.com/manual/1957606/Siemens-1lg0.html?page=8) | Maker's manual, terminal links |
| 10 | Pepperl+Fuchs [three-wire output](https://www.pepperl-fuchs.com/en/gp30906) and [connection types](https://www.pepperl-fuchs.com/en/gp28962) | Maker's technical guide |
| 11 | [AutoCAD Electrical 2015, IEC symbol library](https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-Electrical/files/GUID-42020FCA-1354-4458-970C-8871A88ECCA9.htm) | Library of a CAD product, not a standard |

## On-delay and off-delay timer

| Item | What the sources show | Decision |
|---|---|---|
| Coil, on-delay | Source 1 prints 07-15-08 (slow-operating): the coil rectangle with a small box holding a cross at one end. Source 7 draws the on-delay coil with the same mark | The mark runs along the long side of `relay_coil`, because the leads of the library coil leave at the short sides |
| Coil, off-delay | Source 1 prints 07-15-07 (slow-releasing): the small box is filled | The same place, filled |
| Plain rectangle for a timer coil | Source 4 draws the timer coil as a plain rectangle | Not taken. A reader could not tell a timer from a relay |
| Timed contacts, NO and NC | Source 3 draws all four kinds. Where the open side of the arc faces the contact, the contact is delayed on operation. Where the back of the arc faces it, the contact is delayed on release. Source 4 draws the NO and NC kinds delayed on operation in the same way | The same rule for NO, NC and changeover |
| Wording | Source 4 uses 限時動作瞬時復帰 and 瞬時動作限時復帰. Source 6 lists the same kinds for make and break contacts | 限時動作 and 限時復帰 |
| Changeover contact | not confirmed. Source 7 gives a changeover contact with its terminals, no source gives a rule for the mark | The mark on the side away from the movement of the blade |
| Symbol numbers of the timed contacts | not confirmed. Source 2 prints 07-05-03 and 07-05-04, but the page does not state clearly which kind they name. Source 5 confirms only that section 5 covers timed contacts | No number is written |
| Terminals | Source 7: A1-A2, 15-16/18 and 25-26/28 changeover, 17-18 make | Default numbers. 15-16 for a single NC contact is our reading of the 15-16/18 contact |
| Letters | Source 7: K. Source 3: TLR | K in the standard set, TLR in the Japanese set |

## Thermal overload relay

| Item | What the sources show | Decision |
|---|---|---|
| Heater element | Source 1 and source 2 print 07-15-21: a rectangle with a conductor that steps sideways | The same shape in each pole |
| Three poles | Source 8 draws three adjoining boxes with terminals 1/2, 3/4, 5/6. Source 4 draws heaters in two phases only | Three poles, at the pitch of `contactor_3p` |
| Contacts | Source 8: 95-96 opens and 97-98 closes on a trip. Source 7 uses the same numbers | Default numbers 95-96 and 97-98 |
| Mark on the contact | Source 1 prints 07-09-03 for the break contact of a thermal relay. Its make contact: not confirmed | The stepped line on both contacts |
| Manual reset | Source 4 adds a circle at the contact | Not taken. Some products reset automatically |
| Letters | Source 7: F. Source 3 and source 4: THR | F in the standard set, THR in the Japanese set |

## Three-phase motor with six terminals

| Item | What the sources show | Decision |
|---|---|---|
| Shape | Source 7 draws a circle with M 3~, U1 V1 W1 on one side and U2 V2 W2 on the other. Source 4 does the same with U V W and X Y Z | The circle of `motor_3ph` with three leads at the top and three at the bottom |
| Symbol number | not confirmed. Source 6 lists a three-phase cage motor. We found no induction motor with both ends of each winding brought out | No number is written |
| Delta links | Source 9: U1 with W2, V1 with U2, W1 with V2. The main circuit of source 7 gives the same pairs | Used in the star-delta example |
| Star link | Source 9: U2, V2 and W2 joined | Used in the star-delta example |

## Proximity switch, three-wire DC

| Item | What the sources show | Decision |
|---|---|---|
| Sensing part | Source 1 prints 07-19-01 for the proximity sensor: a diamond with two parallel lines | The left part of the box |
| Whole symbol | Source 10 draws a box in two parts, the diamond on the left and a make contact on the right, with three leads. Source 6 describes proximity switches in section 20. Number: not confirmed | The same arrangement |
| Terminals | Source 10, with reference to EN 60947-5-2: 1 brown plus, 3 blue minus, 4 black output | Numbers 1, 4 and 3 are printed on the symbol |
| NPN and PNP | Source 10: with NPN the load is between plus and output, with PNP between output and minus | NPN has the contact between 4 and 3, PNP between 1 and 4. The words NPN and PNP inside the box are our own addition |
| Letters | not confirmed | PX is a suggestion |

## Solenoid valve

| Item | What the sources show | Decision |
|---|---|---|
| Coil | Source 1 and source 2 print 07-15-01 for the general operating device: a rectangle | The rectangle of `relay_coil` |
| Valve mark | Source 11 draws the coil with a dashed line to a valve of two triangles | The same arrangement |
| Place in JIS C 0617 or IEC 60617 | not confirmed. The text of part 7 in source 6 has no valve | No number is written |
| Terminals | not confirmed | 1 and 2 are a suggestion |
| Letters | Source 3: SV | SV in both sets |

## Not read

The IEC 60617 database, the full text of JIS C 0617:2024, IEC 81346-2, EN 50005, and the documents of Omron and Balluff
on proximity switches could not be opened. Statements about them were not used.
