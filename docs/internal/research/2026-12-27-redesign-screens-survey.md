# UI reference survey for the redesign screens (screens 32 to 37)

Date: 2026-12-27 · Japanese: [2026-12-27-redesign-screens-survey.ja.md](2026-12-27-redesign-screens-survey.ja.md)

## Purpose

This note records the sources behind the design proposals in `design/opendesign/screens/32` to `37`.

How to read it:

- ACADE means AutoCAD Electrical.
- A link without a mark points to a page that was fetched and read. The Japanese help pages were read.
- A link marked (s) was seen only as a search-result excerpt. Confirm it before depending on the exact wording.
- "not verified" means no source was found. It does not mean the feature is absent.

## 32. Reference of a device, duplicates, renumbering

| Source | What we took | Decision |
|---|---|---|
| [ACADE Insert/Edit Component](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-DD7E092D-852F-42D8-A789-CC38914275CE.htm) | A tag field with a fixed check box. A tag in use gives a warning and a free tag. After a change the program asks whether to update the related symbols | The tag applies to every symbol of the device by default; a used tag is refused and a free one is offered |
| [ACADE Retag components](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-3BAD785F-BE0E-4F45-AB5A-92793858FF49.htm) | Scope: one, group, drawing, project. Fixed tags are left alone | Scope: project, current sheet, selected parts. Fixed references are listed as unchanged |
| [EPLAN numbering result preview](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/offlinenumerationgui_d_ergebnisvorschau.htm) | A table with error, name, new tag and placement. The new tag can be edited and an error cell is red | The same table before the run |
| [ACAD-DENKI basic functions](https://www.alfatech.jp/products/acad-denki/baseFunction.html) | Duplicate check at entry; a batch change carries to the coil and contacts on other pages | Confirms both behaviours for Japanese users |
| [ACADE Drawing audit](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-7CA879C4-035D-4475-9BD9-2299F1A11F98.htm) | A list of duplicate components | Duplicates of an old file appear in the verification results only |

## 33. Wire numbers

| Source | What we took | Decision |
|---|---|---|
| [ACADE Fixed wire numbers](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-1EE5717A-2D0F-49E0-AC48-A5665252C952.htm) | 線番確定: a fixed number does not change when tagging runs again | 確定 is the word for a number that no run changes |
| [EPLAN Number and name connections](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/wirenumberinggui_d_verbnumbezeichnen.htm) | Overwrite: all / except manual setting / none. Start value and increment. Uniqueness range. 手動設定 mark | Three modes in the same order of effect; 手動 is the word for a typed number |
| [ACADE Wire tagging](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-4104A28D-6112-4DB5-87E4-870817956BF6.htm) | Target: whole project, whole drawing, selected wires | Target: project, current sheet, selected wires |
| [ACADE Wire Numbers tab](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-8395DE54-9DA0-45E6-9791-1B3CADAFDA5D.htm) | Format, start, increment, exclude, per wire display | The fields of the format dialog |
| [ACADE Wire number formats](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-33962B71-757A-45B4-8B69-06E8E2F12EDA.htm) | Sheet and sequence as replaceable parts, for example 02-100 | The preset that combines the sheet number |
| [EPLAN Numbering formats](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/offlinenumerationgui_d_nummerierungsformate.htm) | Schemes; available format elements and selected format elements | Presets, plus a row of format elements. Our dialog has one row, not two lists |
| [EPLAN Counter format](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/wirenumberinggui_d_formatzaehler.htm) | Minimum number of digits, fill character, reset per page | Digits and reset range |
| [ACAD-DENKI basic functions](https://www.alfatech.jp/products/acad-denki/baseFunction.html) | Keep or remove existing numbers; a check for duplicates and for different numbers on one net | Duplicate and two-number warnings |
| [SOLIDWORKS Electrical numbering](https://help.solidworks.com/2022/English/swelec/NumberingParameters.htm) (s) | Numbering per equipotential or per wire | Per-connection numbering is a later stage and is not shown |

## 34. Electrical properties

| Source | What we took | Decision |
|---|---|---|
| [ACADE Insert/Edit Component](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-DD7E092D-852F-42D8-A789-CC38914275CE.htm) | A ratings group (定格) with default values | The section shows only the values that the checks use |
| [EPLAN Function template](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/articlesgui_r_funktionsschablone.htm) | The part record carries the function data | A value from the parts database shows its source |

## 35. Connections

| Source | What we took | Decision |
|---|---|---|
| [ACADE Edit Wire Connection Sequence](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-FF19EF8A-1A80-499A-BFAE-E85B1472D923.htm) | A list with move up, move down; inside and outside of a terminal; remove all | List with move buttons and a command that returns to the drawing order |
| [EPLAN Connection properties](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/connectionbrowsergui_k_verbindungseigenschaften.htm) | Source and target; wire termination and stripping length at each end; cross-section | End treatment and stripping length for From and To |
| [EPLAN Net based wires](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/netbasedwires_k_prinzip.htm) | The order inside a net is set after drawing, in a dialog | The same: the drawing gives the net, the dialog gives the order |
| [ACAD-DENKI Wiring Plan](https://www.alfatech.jp/products/acad-wp/function2.html) | FromTo, size of the crimp terminal, mark tube | From-To, part number of the end treatment |

## 36. Function and location of a device, reference format

| Source | What we took | Decision |
|---|---|---|
| [EPLAN Structure of a device tag](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/devicetaggui_k_aufbauvonbm.htm) | = function aspect, + location aspect, - device tag | 機能 (=) and 位置 (+), always with the sign |
| [ACADE Components tab](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-A9B7EC68-7A3C-4CEE-82C3-670D4B0BD09D.htm) | Tag format, combined installation/location mode, hide the part that equals the drawing default | A project setting with a live preview |

## 37. Sheets and notes after opening an old file

| Source | What we took | Decision |
|---|---|---|
| [EPLAN Numbering pages](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/pagebrowsergui_h_seitennummerieren.htm) | Rename in place, Enter confirms | Same behaviour as screen 03 |
| [SOLIDWORKS Previous Release Check](https://help.solidworks.com/2025/English/SolidWorks/Sldworks/r_previous_release_check_dialog_box.htm) (s) | A dialog that lists items that need attention | One dialog with a list, shown once |

## Not verified

- ECAD DCX and SEE Electrical help pages: no readable page was found, only product pages.
- The field names of technical data in EPLAN, and the terms of JIS C 0452-1 and JIS C 2805: the documents could not be read.
- Names of end treatments (棒端子, 棒端子 (2線用), 丸形端子, Y形端子) come from search excerpts of parts suppliers (s).
- The Japanese wording of a list of notes after a file conversion: not verified.
