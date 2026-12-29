# Survey: product sites and READMEs for the landing page

Date: 2026-12-29 · Japanese: [2026-12-29-landing-and-readme.ja.md](2026-12-29-landing-and-readme.ja.md)

## Purpose

MadakeCAD gets a landing page on GitHub Pages and a new README. This note records how comparable projects order their
pages and what we decided. Texts are paraphrased; no text, picture or logo of another project is used.

- The home pages were read as page text, not as a rendered view. The section order comes from that text.
- "not read" means that the page refused the request or that its host did not answer.

## Sources

| Kind | Source | How far it was read |
|---|---|---|
| Open-source CAD / EDA | [KiCad](https://www.kicad.org/), [download page](https://www.kicad.org/download/) | Read |
| | [FreeCAD](https://www.freecad.org/), [download page](https://www.freecad.org/downloads.php) | Read |
| | [QElectroTech](https://qelectrotech.org/) | Read. The closest product: free software for industrial electrical diagrams |
| | [LibrePCB](https://librepcb.org/), [download page](https://librepcb.org/download/) | Read |
| | [OpenSCAD](https://www.openscad.org/) | Read |
| Desktop apps | [Yaak](https://yaak.app/), [GitButler](https://gitbutler.com/), [Spacedrive](https://spacedrive.com/), [Jan](https://jan.ai/), [Zed](https://zed.dev/) | Read. Jan and Zed were cut off near the end |
| Commercial electrical CAD | [EPLAN Electric P8](https://www.eplan.com/de-en/products/eplan-electric-p8) | English page read |
| | [AutoCAD Electrical toolset](https://www.autodesk.com/jp/products/autocad-electrical/overview) | Page not read (403). Search excerpts only |
| | [ACAD-DENKI](https://mono.ipros.com/product/detail/2000930742), [ECAD DCX](https://pr.mono.ipros.com/ecad-sol/product/detail/2001500250/) | Manufacturers' own sites not read. Search excerpts of their product listings only |
| READMEs | [KiCad](https://github.com/KiCad/kicad-source-mirror), [FreeCAD](https://github.com/FreeCAD/FreeCAD), [LibrePCB](https://github.com/LibrePCB/LibrePCB), [QElectroTech](https://github.com/qelectrotech/qelectrotech-source-mirror), [OpenSCAD](https://github.com/openscad/openscad), [Yaak](https://github.com/mountain-loop/yaak), [Jan](https://github.com/janhq/jan), [GitButler](https://github.com/gitbutlerapp/gitbutler), [Zed](https://github.com/zed-industries/zed) | Headings, length, pictures and badges counted |

## What the sites do

| Question | Finding | Seen in |
|---|---|---|
| First screen | One line that names the kind of product, one or two sentences, a download button, a second button (documentation or pictures) | QElectroTech, FreeCAD, LibrePCB, Yaak |
| Facts under the buttons | Supported systems, sometimes with version and license | QElectroTech (version, systems, license), Yaak (systems) |
| Main picture | A picture of the program or of a drawing, directly after the first text | KiCad, QElectroTech, Yaak |
| Order of the body | One feature per block with its own picture; the task order of the user (schematic, board, 3D) | KiCad, LibrePCB, QElectroTech |
| Download | Grouped by operating system, then by processor and file type. The version is written above the list | FreeCAD, LibrePCB |
| Warnings | Signing state and "set the executable flag" next to the file; unstable builds marked as not for production | LibrePCB, FreeCAD |
| Automation and AI | A block of its own with the real command or protocol name | QElectroTech (MCP), LibrePCB (CLI), Yaak (agents) |
| End of the page | Documentation, source code, license, community links | Most sites |
| Language switch | A visible list of languages with a URL per language | FreeCAD, QElectroTech |
| Donations, news, testimonials, user counts | Common | KiCad, FreeCAD, Yaak, Jan |

## What the READMEs do

| Question | Finding | Seen in |
|---|---|---|
| Length | Mostly 300 to 800 words. Longer ones hold build instructions or full feature lists | Zed 300, KiCad 383, GitButler 456, FreeCAD 533, Yaak 560, LibrePCB 730, Jan 755; OpenSCAD 1789, QElectroTech 2982 |
| Order | What it is, install, features, build, contributing, license | LibrePCB, Jan, Yaak |
| Old README of MadakeCAD | 1332 words, seven badges, long feature bullets that repeat the chapters in `docs/` | - |

## Words

The Japanese terms follow `design/opendesign/DESIGN.md` and the manual: 回路図, 線番, 端子台, 部品表, 帳票, 検証, 盤レイアウト.
The excerpts of the commercial products use the same words for the same things: 線番 (Autodesk), 部品表, 帳票,
端子台表 (ECAD DCX), 端子図 and 部品表 (EPLAN). EPLAN shows its reports as pictures of real pages (bill of material, PLC
connection diagram, graphical report), which is how our drawing set is shown.

## Decisions

| Point | Decision | Reason |
|---|---|---|
| First line | Names the product: a CAD for electrical drawings of control panels and machines | The visitor must know the category at once |
| First picture | The sample circuit "forward/reverse" as exported by MadakeCAD, with buttons that enlarge a part (contact references, wire numbers, terminal strip, title block) | An electrical designer judges the tool by the drawing. The picture is product output, not a mock-up |
| Second picture | The pages of the drawing set that one command writes from the sample "conveyor panel" | Shows reports without a claim |
| Order | Drawing, output, checks and their limits, PLC and panel, sample circuits, AI and automation, data exchange, download, notes | The order of the work |
| Limits | A section of its own on the page and in the README | The drawings are used for equipment. LibrePCB and FreeCAD place their warnings next to the file |
| Download | One table by system with the file types of the real release | FreeCAD, LibrePCB |
| Language | Japanese at `/`, English at `/en/`, a link in the header | FreeCAD, QElectroTech. No automatic redirect, so a link always shows the same page |
| Left out | Donations, news, testimonials, user counts, comparison tables with named products, animated backgrounds | We have no data for them, or they do not help the visitor |
| README | At most three badges, one picture before the first heading, short features, table of chapters; detail stays in `docs/` | The length of the READMEs above, and the project's own documentation rules |
| Language | English is the default (`/`), Japanese is at `/ja/`. Both pages link to each other | Request of the user, 2026-12-29 |
| Order of publishing | A new release first, then the site. The build refuses release 0.5.0 and older | Decision of the user, 2026-12-29; v0.5.0 cannot open the samples |

## The release and the samples

Checked on 2026-12-29: the newest release is v0.5.0 (2026-10-26). It reads the file format up to 19 and refuses newer files.
The ten sample circuits have format 46, so **v0.5.0 cannot open them**, and functions made after October are not in it
(for example autosave, timers and study cases). 834 commits lie between that release and this page. The page and the README
describe the source code, so a new release is needed before the page is published. Until then the README says that the
samples need a build from source.

## How the facts were checked

| Claim | Check |
|---|---|
| 74 bundled symbols | `GET /api/v1/symbols` of the current code returned 74 |
| Samples open and are verified | `madake open` and `madake verify` on all ten samples, `madake sim` on samples 01 and 05, with ngspice. See the table below |
| 24-page drawing set | `madake export pdf-book` on sample 10 wrote 24 pages: cover, 6 sheets, 17 report pages |
| Files of the release | `gh release view v0.5.0` |
| Provider state | `docs/09-ai-assistant.md` (some routes are tested with mock servers only) |
| Not checked | Installing the release on Windows and Linux |

Result of `madake verify` on the samples. Every sample also lists items that were not evaluated, mostly because lengths
or ratings are not entered.

| Samples | Errors | Warnings |
|---|---|---|
| 01, 02, 03, 06, 08 | 0 | 0 |
| 04, 05, 07 | 0 | 1 (the unused N pin of the supply) |
| 09 | 0 | 6 (unused PLC pins; loads switched by a PLC output cannot be reached from the supply) |
| 10 | 0 | 5 (the same reasons) |
