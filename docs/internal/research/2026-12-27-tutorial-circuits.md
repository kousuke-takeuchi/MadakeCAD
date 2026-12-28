# Tutorial sample circuits: survey and choice

Date: 2026-12-27 · Japanese: [2026-12-27-tutorial-circuits.ja.md](2026-12-27-tutorial-circuits.ja.md)

Status: the ten circuits were approved on 2026-12-28. Circuits 1, 2, 3 and 8 are built (generator, samples, tests and
tutorial pages). Circuits 4-7, 9 and 10 wait for the new symbols, whose design needs approval.

## Purpose

Tests and manual pages need drawings that can be published. Ten textbook circuits are drawn from scratch for this.
Nothing is taken from confidential drawings: device names, titles and numbers are invented, and part numbers are samples.

## What other products teach

| Source | Read | Example circuits |
|---|---|---|
| [AutoCAD Electrical tutorials](https://help.autodesk.com/cloudhelp/2027/JPN/AutoCAD-Electrical/files/GUID-278B5C59-687D-43E8-BC2C-8FDE467D8167.htm) | index and part of the pages | Order: project, title block, ladder wiring, components, circuits (three-phase motor, dual power feed), PLC, terminals, wire numbers, panel layout, reports |
| [AutoCAD Electrical Circuit Builder](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-7A126BD8-6083-4D71-B3E1-4ADC87408DA4.htm) | page | Non-reversing three-phase motor starter: fuses, overload, motor, disconnect at the load |
| [EPLAN Electric P8 beginner's guide](https://www.slideshare.net/slideshow/beginners-guide-eplanelectricp8version21us/23568575) (2011, third-party copy) | first part as text, the rest as a summary | One project: page 1 power supply (switch, fuses, transformer, rectifier, motor starter, terminals, cable), page 3 control (stop, emergency stop, start, relay with holding contact, lamp) |
| [SOLIDWORKS Electrical exercises](https://help.solidworks.com/2024/english/swelec/c_swelec_tutorials_schem_04.htm) | exercises 4 and 7 in part, 1-3, 5, 6, 8-10 introduction only | One project extended over the exercises: motor circuit with 48 V control, terminal strip, numbering, parts with a reversing starter, PLC, reports, cabinet layout |
| [Nagano prefecture, skills test guide for electrical maintenance, grade 3](https://www.edu-ctr.pref.nagano.lg.jp/kjouhou/jousan/sangyou/shiryou/kougyo/eh-nyumon.pdf) | table of contents and circuit names | Twelve basic circuits in order: (1) NO contact, (2) NC contact, (3) AND, (4) OR, (5) self-hold, (6) first-input priority (interlock), (7) new-input priority, (8) three-way switch, (9) on-delay, (10) off-delay, (11) one-shot, (12) flicker |
| [Mitsubishi Electric course, star-delta](https://www.mitsubishielectric.co.jp/fa/ssl/learn/el/eln/course/fa_0136/cha_3/03030004.html) | page | Three contactors: star, delta, main |
| [QElectroTech examples](https://api.github.com/repos/qelectrotech/qelectrotech-source-mirror/contents/examples) | file names only | Lighting, distribution board, transfer switch, photovoltaic, industrial schematics |

Not read: SEE Electrical (access refused), PC SCHEMATIC PDFs, the SOLIDWORKS training book, the Autodesk panel and report tutorials.

## The ten circuits

Each circuit adds a few functions to the ones before it. Circuit 10 reuses 3, 4, 8 and 9.

| No. | Circuit | Functions taught | Source | Bundled symbols missing |
|---|---|---|---|---|
| 1 | Push button and lamp (AND, OR) | new project, place, wire, simulate, verify, save | Nagano (1)-(4); EPLAN page 3 | none |
| 2 | Self-holding relay | relay coil and contacts as one device, contact cross-reference, operating contacts in the simulation | Nagano (5); SOLIDWORKS exercise 4; EPLAN page 3 | none |
| 3 | Control power supply (AC to 24 V DC) | title block, second sheet, net labels across sheets, wire numbers, earth | EPLAN page 1; SOLIDWORKS exercise 4 | none (the AC side needs the AC calculation in review) |
| 4 | Direct-on-line motor starter | three-phase wiring, wire size and colour, part numbers, terminal strip, cable | ACADE Circuit Builder; EPLAN pages 1 and 3; SOLIDWORKS exercises 4 and 5 | thermal overload relay |
| 5 | Forward and reverse with interlock | copy and macro, renumbering devices, checking the interlock with study cases | Nagano (6); SOLIDWORKS exercise 7 (reversing starter part) | thermal overload relay |
| 6 | On-delay timer and flicker lamp | timer device, changeover contacts, notes on the drawing | Nagano (9)-(12) | timer coil and timed contacts |
| 7 | Star-delta starter | three contactors, six motor terminals, connection order, From-To wire list | Mitsubishi Electric course; Nagano (9) | timer, thermal overload relay, motor with six terminals |
| 8 | Emergency stop with reset | start template, NC contacts, revision record, finding a broken wire with a study case | EPLAN page 3; bundled template | none |
| 9 | PLC inputs and outputs | PLC modules, I/O table, addresses, CSV import, generated I/O sheet | ACADE PLC tutorial; SOLIDWORKS exercise 8 | proximity switch, solenoid valve |
| 10 | Conveyor control panel (complete set) | combining 3, 4, 8 and 9, terminal chart, bill of materials, panel layout, complete PDF | SOLIDWORKS exercises 9 and 10; ACADE panel layout and report tutorials (titles only) | as in 4 and 9 |

Left out: new-input priority, three-way switch, off-delay and one-shot (variations of 2 and 6), lighting and photovoltaic
(outside industrial control).

## Before the drawings

- The library has no timer, no thermal overload relay, no six-terminal motor, no proximity switch and no solenoid valve. The existing
  motor starter template draws the overload relay as a plain switch. These symbols come first, with their look checked against
  the published JIS C 0617 symbols and approved by the user.
- The simulation has no time axis. In 6 and 7 the state before and after the time is shown by operating the contacts.
- 8 teaches drawing, not safety design. The page says so.

## Deliverables per circuit

1. A finished `.mdkproj`, written by a generator like `demo_seed`, so that a file format change regenerates it.
2. A tutorial page (`manual/tutorials/`) from an empty project to the finished drawing, with screenshots.
3. A manual test case linked from the page.
4. An automated test: the generated drawing has no verification error, and its netlist, wire list and simulation match the
   values written in the test.

Screenshots are taken with a separate user folder, so that no chat history, part or macro of the person appears.
