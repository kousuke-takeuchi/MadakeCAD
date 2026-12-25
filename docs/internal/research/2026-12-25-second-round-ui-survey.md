# UI reference survey, second round (screens 27 to 31)

Date: 2026-12-25 · Japanese: [2026-12-25-second-round-ui-survey.ja.md](2026-12-25-second-round-ui-survey.ja.md)

## Purpose

This note records the sources behind the five design proposals in `design/opendesign/screens/27` to `31`.

How to read it:

- A link without a mark points to a page that was fetched and read.
- A link marked (s) was seen only as a search-result excerpt. Confirm it before depending on the exact wording.
- "not verified" means no source was found. It does not mean the feature is absent.

## 27. Message list

| Source | What we took | Decision |
|---|---|---|
| [EPLAN Message management](https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/msgmanagementgui_d_meldungsverwaltung.htm) | A table of messages, a filter, and a popup command that deletes the displayed messages | A table with a severity filter and a clear command |
| [EPLAN System messages](https://eplan.help/en-us/Infoportal/Content/Plattform/2.8/Content/htm/errorhelp_k_start.htm) (s) | A log of runtime messages, separate from the drawing check results, classed by severity | Keep the message list apart from the verification results |
| [AutoCAD COPYHIST](https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-LT/files/GUID-2B86E8F7-B846-4113-B9EE-1F5010A8515D.htm) (s) | The command history can be copied to the clipboard | Copy one row or all displayed rows |
| [VS Code 1.21 release notes](https://code.visualstudio.com/updates/v1_21) (s) | A status bar item opens the list of notifications and shows a count | Open the list from the status bar; show the count of unread errors |
| KiCad ERC dialog ([survey of the first round](2026-12-25-ui-reference-survey.md)) | Severity check boxes filter the list | Severity badges act as filter buttons, as in screen 06 |

Clearing the VS Code notification list and copying from its Output panel: not verified.

## 28. Wire part table

| Source | What we took | Decision |
|---|---|---|
| [AutoCAD Electrical Create/Edit Wire Type](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-2343FAB6-7D7F-439E-A45F-CB1E9DE8719D.htm) | A grid with Used, Wire Color, Size; editing in place; Import; Remove Layer | An editable grid with an "in use" column, colour, size, import and row removal |
| [AutoCAD Electrical, work with wire types](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-FF4EBBDF-3143-4C3C-A999-5538F8361196.htm) (s) | New rows are typed into a blank row | A button that adds a row (the project's existing grid pattern) |

The CSV columns and the rule that the first matching row wins come from `madake-core/src/wire_parts.rs`, not from another product.
Entry point: ACADE keeps wire types on the Schematic tab, so the button goes to the schematic tab.

## 29. 3D model of a part

| Source | What we took | Decision |
|---|---|---|
| [SOLIDWORKS Electrical manufacturer part properties](https://help.solidworks.com/2022/english/swelec/DialogPartProperties.htm) (s) | The catalog part carries a "3D part" field used for 3D layout | Store the model on the part number in the part DB, not on the drawing |

Field label and file picker behaviour of SOLIDWORKS: not verified (the fetched page had no body).
The supported formats come from `freecad-addon/madakecad_link/linking.py` (`MODEL_EXTENSIONS`, `FCSTD_EXTENSIONS`).

## 30. Deleting agent conversations

| Source | What we took | Decision |
|---|---|---|
| [VS Code, manage chat sessions](https://code.visualstudio.com/docs/chat/chat-sessions) | Right-click a session and choose Delete; deletion is permanent | A context menu entry, plus a trash button on the row |
| [ChatGPT, delete and archive chats](https://help.openai.com/en/articles/8809935) | Delete one chat with a confirmation; "Delete all chats" with a confirmation; no restore | Offer both, each with a confirmation |

A delete-all command in VS Code: not verified.

## 31. Scale of panel layout sheets

| Source | What we took | Decision |
|---|---|---|
| [EPLAN page scale](https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/gededitgui_k_seitenmassstab.htm) | The scale is a page property of graphics and mounting panel pages; dimension values do not change with it | A property of the panel layout sheet; dimensions keep real values |
| [AutoCAD Electrical panel drawing configuration](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Electrical/files/GUID-9DFEB04A-28A9-4DB6-89FB-E7E585D9D427.htm) | A scale factor is applied when footprints are inserted | Not adopted: it changes the size of the drawn parts instead of the sheet |
| [JIS Z 8314:1998 table, secondary site](https://www.natuo.com/jiskikakutasirilyou/jiskikakutasirilyou3/jiskikakutasirilyou3meinn12301.html) (s) | Recommended reductions 1:2, 1:5, 1:10, 1:20, 1:50, 1:100 and larger; full size 1:1; written A:B | Offer 1:1, 1:2, 1:5, 1:10, 1:20 |

The series was not checked against the text of the standard itself.
