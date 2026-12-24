# UI reference survey of established electrical CAD tools

Date: 2026-12-25 · Japanese: [2026-12-25-ui-reference-survey.ja.md](2026-12-25-ui-reference-survey.ja.md)

## Purpose

This note records how established electrical CAD tools lay out the operations we are about to design. MadakeCAD follows the majority pattern and does not invent its own look.

How to read it:

- ACADE means AutoCAD Electrical. EPLAN means the EPLAN Platform (Electric P8). DENKI means ACAD-DENKI. SEE means SEE Electrical.
- A link without a mark points to a page that was fetched and read.
- A link marked (s) was seen only as a search-result excerpt. Confirm it before depending on the exact wording.
- "not verified" means no source was found. It does not mean the feature is absent.
- Menu paths differ between releases. The pages read range from 2015 to 2027.

## 1. Ribbon tabs and panels

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| ACADE | Tab order: Project, Schematic, Panel, Reports, Import/Export Data, Conversion Tools (plus Symbol Builder) | プロジェクト, 回路図, パネル, レポート, データを読み込み/書き出し, 変換ツール, シンボル ビルダ | Task tabs | [ja][E-rib], [en][E-ribE] |
| ACADE | Schematic tab, panels in order | クイック ピック, コンポーネントを挿入, コンポーネントを編集, 回路クリップボード, 配線/線番を挿入, 配線/線番を編集, その他のツール, パワー チェック ツール (Quick Pick, Insert Components, Edit Components, Circuit Clipboard, Insert Wires/Wire Numbers, Edit Wires/Wire Numbers, Other Tools, Power Check Tools) | - | [ja][E-rib] |
| EPLAN | File (Backstage), Home, Insert, Edit, View, Tools | ファイル, ホーム, 挿入, 編集, ビュー, ツール | 挿入, 編集 and ビュー appear only while an editor is open. Home groups: クリップボード, ページ, 3D レイアウト スペース, グラフィカル プレビュー, テキスト, 編集, 検索 | [ui][P-ui], [Tools tab][P-msg] |
| EPLAN | "Devices" and "Connections" tabs | not verified | - | - |
| SEE | Ribbon with Home and Electrical tabs | Home, Electrical | Full tab list not verified | [tutorial][S-tut] |
| DENKI | Ribbon menu is supported | リボンメニュー対応 | Tab and panel layout not verified | [functions][D-base] |
| KiCad | Toolbars (top, left, right), no ribbon | - | - | [manual][K-ee] |

**Majority pattern.** Commercial electrical CAD uses a ribbon with task tabs, and groups on a tab follow the work order: insert, edit, wire, check.

**Decision for MadakeCAD.** Keep the ACADE order: プロジェクト, 回路図, パネル, レポート, データを読み込み/書き出し. On 回路図, order the panels コンポーネントを挿入, コンポーネントを編集, 配線/線番を挿入, 配線/線番を編集.

## 2. Junctions, signal references, text

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| ACADE | 回路図 > 配線/線番を挿入 > 交点マークを挿入 dropdown | 交点マークを挿入, 角度付きティー マーカーを挿入 (Insert Dot Tee Markers, Insert Angled Tee Markers) | Click at or near the intersection. Space or Enter cycles the four angled directions, Esc ends. Can be inserted automatically by a drawing property | [ja][E-tee], [en (s)][E-teeE] |
| ACADE | 回路図 > 配線/線番を挿入 > 呼び合い矢印 dropdown | 呼び合い矢印, 発側矢印, 着側矢印 (Source / Destination Signal Arrow) | Click near the wire end, enter a unique code in 発側 - 呼び合いコード (optional description), OK. The destination arrow takes the same code | [ja][E-arrow] |
| EPLAN | 挿入 > シンボル group | T 分岐, ダブル ジャンクション (T-node, double junction) | Pick the button, choose the variant in the direction dialog, place. Option: ポイントとして描画する | [ja][P-tee] |
| EPLAN | 挿入 > シンボル > 中継ポイント | 中継ポイント (interruption point) | Click to place, enter 表示 DT on the 中継ポイント tab, or pick an existing one with [...] | [ja][P-int] |
| EPLAN | 挿入 > ケーブル / 接続 > 接続 dropdown | 電位定義ポイント (potential definition point) | Place on a connection | [en (s)][P-pdp] |
| EPLAN | 挿入 > テキスト group (also ホーム > テキスト) | テキスト (text) | Enter text in the property dialog, テキスト tab. Ctrl+Enter for a new line | [en (s)][P-text] |
| DENKI | Wiring commands | 交点マーク自動発生, 渡り線呼合い処理 | Junction marks are generated automatically. Jumper references are processed by auto drawing | [functions][D-base] |
| KiCad | Right toolbar | Junction; local, global, hierarchical label | Junction dots are added automatically when a wire starts or ends on a wire | [manual][K-ee] |
| SEE | Electrical ribbon | Potential (Top F11, Bottom F12), wire reference arrows | Same name links the references | [tutorial][S-tut] |
| SEE | Quick access | Text (Ctrl+T), edit (Ctrl+E) | Enter text, then click to place | [tutorial][S-tut] |

**Majority pattern.** T junctions get a mark automatically, with a manual insert command as a supplement. Cross-page or broken connections are a placed reference symbol that is linked by a shared code or name.

**Decision for MadakeCAD.** Insert the junction dot automatically. Put 交点マークを挿入 and 呼び合い矢印 (発側矢印, 着側矢印) in 配線/線番を挿入. The arrow dialog has コード and 説明, and lists existing codes. Text is a plain place-and-type command.

## 3. Rotate and mirror

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| ACADE | 回路図 > コンポーネントを編集 > コンポーネントを修正 dropdown | コンポーネントを逆向き/反転 (Reverse/Flip Component) | For two-connection components. Flip graphics only or with attributes | [ja][E-man], [en (s)][E-manE] |
| ACADE | Same dropdown, and the panel itself | スクート, 位置合わせ, コンポーネントを移動; NO/NC 切り替え (Scoot, Align, Move, Toggle NO/NC) | Select the object on the drawing | [ja][E-man] |
| ACADE | Insert time | - | Symbol orientation follows the underlying wire. A general "rotate component" command was not found; only コネクタ回転 is listed | [insert (s)][E-ins], [commands][E-cmd] |
| EPLAN | 編集 tab > グラフィックス group | 回転, ミラー (Rotate, Mirror) | Select, set the origin or mirror axis, click. Symbols: 90 degree steps, horizontal or vertical axis. Ctrl keeps the original | [ja path][P-rot], [ja steps][P-rot29] |
| EPLAN | While inserting | - | Tab rotates the connection direction; Ctrl + mouse cycles variants. Ctrl+R rotates graphics | [en (s)][P-rotE] |
| KiCad | Hotkeys and context menu, during and after placement | R, X, Y (rotate, mirror) | Press the key | [manual][K-ee] |
| DENKI, SEE | not verified | not verified | - | - |

**Majority pattern.** Rotate and mirror work both during placement and on a selection, by key and by command, in 90 degree steps.

**Decision for MadakeCAD.** Put 回転 and ミラー in コンポーネントを編集 and in the context menu. Accept R and X/Y keys during placement and on a selection, as KiCad does.

## 4. Current wire type, colour and size

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| ACADE | 回路図 > 配線/線番を編集 > 配線タイプを修正 dropdown | 配線タイプ作成/編集, 配線タイプ変更/変換, 配線タイプを同期 | Grid with 使用済み, 配線色, サイズ, 画層名 (plus user columns). 選択した値を既定にする sets the current type. Layer name is built from colour and size, e.g. RED_20 | [ja tasks][E-wt], [ja dialog][E-wtd] |
| ACADE | While drawing a wire | 配線タイプ設定 | The prompt shows the current type. Type T to open the dialog and override | [ja][E-wire] |
| DENKI | Wire information editing; user-defined wiring | 線種類, 電線サイズ, 電線色, 回路区分 | User-defined wire kinds are copied to wire numbers automatically. Screen layout not verified | [reseller list][D-kb] |
| EPLAN | 挿入 > ケーブル / 接続 > 配置 | 接続定義ポイント (connection definition point) | Place on a connection line, set values on the 接続定義ポイント tab. Exact labels of colour and cross-section fields not verified | [ja][P-cdp] |
| KiCad | Wire properties (E) or net class | width, color, line style | Per selection or net class. No gauge concept in the drawing | [manual][K-ee] |

Japanese sizes: the series 0.3, 0.5, 0.75, 1.25, 2, 3.5, 5.5, 8, 14, 22, 38, 60, 100 sq was not verified against JIS C 3307 in this survey. No surveyed tool showed a dedicated sq selector.

**Majority pattern.** The current wire type is one named combination of colour and size, chosen from a table. It is not two independent controls. A key during wiring reopens the choice.

**Decision for MadakeCAD.** Show the current type as one button in 配線/線番を挿入 (for example "赤 0.75sq"). It opens a table with 使用済み, 線色, サイズ(sq), 名前 and 既定にする. T during wiring opens the same table.

## 5. Zoom

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| AutoCAD | ZOOM command | オブジェクト範囲(E), 図面全体(A), 窓(W), 選択オブジェクト(O), 前画面(P), リアルタイム | Command line options | [ja][A-zoom] |
| AutoCAD | Navigation bar (floating or docked to an edge of the drawing area) | ナビゲーション バー: pan, zoom, orbit | Click the zoom tool | [ja][A-nav] |
| EPLAN | Editor status bar, keys, mouse wheel | ズーム (ウィンドウまたはページ全体), ウィンドウのズーム, 100% 表示 | Alt+3 shows the whole page. Middle drag pans | [status bar][P-ui], [ja][P-zoom], [Alt+3 (s)][P-zoomE] |
| KiCad | Top toolbar, mouse wheel | Zoom In, Zoom Out, Zoom to Page, Zoom to Objects | Wheel zooms, middle or right drag pans | [manual][K-ee] |
| ACADE, DENKI | Inherit AutoCAD (DENKI runs on AutoCAD/BricsCAD) | - | - | [DENKI base][D-2018] |
| SEE | not verified | - | - | - |

**Majority pattern.** Wheel zoom and middle-drag pan, plus whole-page, window and extents commands reachable near the canvas (status bar, navigation bar or toolbar). A percent box was not found in any source.

**Decision for MadakeCAD.** Put ページ全体, 窓ズーム, 選択オブジェクト and the current percent at the right of the status bar. Repeat them on a 表示 tab if one exists.

## 6. Sheet and page operations

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| ACADE | Project Manager, right-click a drawing | 開く, 閉じる, コピー, 除去, 置換, 名前変更, 図面プロパティ, プロジェクトの既定を適用, 貼り付け, 設定の比較 | Context menu. Order is changed by drag and drop | [ja][E-pm], [drag (s)][E-pmE] |
| ACADE | Project Manager, right-click the project | 新規図面, 図面を追加, 並べ替え, プロジェクト表題欄を更新, 図面リスト レポート, プロパティ | Context menu | [ja][E-pm] |
| ACADE | プロジェクト > その他のツール > プロジェクト表題欄を更新 | (Title Block Update) | Choose values (図面の説明, 図面 %D, シート %S, resequence %S), then OK | [ja][E-tb] |
| EPLAN | ホーム > ページ > 新規 | 新規, ページ プロパティ | 新規ページ dialog. Delete from the popup menu 削除 | [ja][P-new] |
| EPLAN | ホーム > ページ > 番号付け; navigator popup 名前の変更 | 番号付け, 名前の変更 | ページの番号付け dialog: start number and increment, with a preview if names collide. Drag to move, Ctrl+drag to copy | [ja][P-num] |
| EPLAN | ホーム > クリップボード, or popup menu | コピー, 挿入 | Paste opens the structure dialog where pages can be renumbered | [en][P-copy] |
| EPLAN | Navigator popup > プロパティ | ページ プロパティ | Edit fields. ページ説明 and 図面番号 can be edited in the list view | [en][P-prop], [ja][P-num] |
| SEE | Workspace panel, right-click; Home ribbon (Alt+N) | New Page | Page Information dialog. Page texts feed the title block | [tutorial][S-tut] |
| KiCad | Hierarchy navigator right-click; Edit menu | Edit page number, Rename | Title block shows the page number | [manual][K-ee] |

**Majority pattern.** A page tree with a right-click menu is the main entry for new, copy, rename, delete and properties. Title block text comes from page and project properties, not from editing the drawn text.

**Decision for MadakeCAD.** Right-click menu on the page list: 新規図面, コピー, 名前変更, 番号付け, 削除, 図面プロパティ. Reorder by drag and drop. 番号付け asks for 開始番号 and 増分.

## 7. Editing several objects at once

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| AutoCAD | プロパティ palette | \*各種\* (\*VARIES\*) | Only common properties are shown. Differing values show \*各種\*. A new value applies to all | [ja][A-prop], [ja common][A-prop2] |
| EPLAN | Property dialog; property overview (ホーム > 編集 > プロパティ概要) | <<...>> | Differing values show <<...>>. Overwriting applies to all of the same type | [ja][P-multi] |
| EPLAN | ホーム > 編集 > テーブル内; navigator popup テーブル内で編集 | テーブル内で編集 (Edit in table) | One row per object, one tab per object type | [en (s)][P-table], [popup ja][P-msg] |
| ACADE | Project-wide utilities; カタログ割り当てをコピー | プロジェクト全体のユーティリティ, 選択した属性を編集 | Command descriptions are brief | [ja commands][E-cmd] |
| KiCad | Properties Manager; Symbol Fields Table | - | Applies to each selected item. Spreadsheet table for all symbols | [manual][K-ee] |
| DENKI | Attribute editing | 属性一括置換, 文字列編集（表形式） | Table-style editing | [functions][D-base] |

Note: the Japanese AutoCAD help writes \*各種\*, not \*多種\*.

**Majority pattern.** A properties view shows common fields with a "differs" marker and writes to all selected objects. A table editor covers bulk work.

**Decision for MadakeCAD.** Show common fields only, with \*各種\* for differing values. Apply as one undo step. Consider テーブル内で編集 later.

## 8. Feedback when a command fails

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| AutoCAD | Command window | for example "Unknown command" | Message text stays in the command history | [support (s)][A-unk] |
| AutoCAD | Status bar icon with balloon | 通知 (balloon) | Used for monitored system variables, not for command errors in general | [ja (s)][A-bal] |
| EPLAN | System messages dialog; error icon at the right of the status bar; popup at the lower right (user setting) | システム メッセージ | The popup link opens the dialog. The icon clears after the dialog is read and closed | [ja][P-sys] |
| KiCad | Message panel and status bar at the bottom | - | Failure wording not verified | [manual][K-ee] |

**Majority pattern.** Errors go to a persistent message place at the bottom of the window. A popup is only an extra pointer to that place.

**Decision for MadakeCAD.** Keep a message log opened from the status bar. On failure, show a short popup at the lower right and an error icon in the status bar. The popup alone must not be the only record.

## 9. Autosave, backup and recovery

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| AutoCAD | オプション > 開く/保存 > ファイルの安全確保 | 自動保存, 間隔(分) | Setting only. No autosave indicator found. A successful autosave is reported on the command line | [ja][A-auto], [message (s)][A-autoM] |
| AutoCAD | 図面修復管理 palette (shown after a crash, or DRAWINGRECOVERY) | 図面修復管理; バックアップ ファイル, 詳細, プレビュー | Each drawing lists recovered, autosave, backup and original files. Menu: すべての図面を開く, 開く, 除去, プロパティ | [ja][A-rec], [files (s)][A-rec2] |
| AutoCAD | File explorer | .bak | Rename .bak to .dwg to restore | [ja][A-bak] |
| EPLAN | ファイル > プロジェクト管理 > オーガナイズ > 復元 | プロジェクトの復元 | Choose バックアップ ディレクトリ and target. Warns that current changes are lost when overwriting an open project | [ja][P-rest] |
| EPLAN | Autosave | not verified | - | - |
| KiCad | Preferences | Auto save, Automatically backup projects, Maximum backups to keep | Settings only | [manual][K-main] |
| KiCad | Auto-Save Recovery dialog (development source) | File, Saved version, Auto-saved copy | Choose per file. Button labels seen only as excerpt: Restore, Keep Current, Keep Both | [source][K-rec], [(s)][K-recS] |
| SEE | System settings; right-click a page | Automatic backup of pages, Load Backup | Restore an earlier copy of a page | [tutorial][S-tut] |

**Majority pattern.** Autosave is silent and configured in options. After a crash, a list compares the saved file with the recovered copy and lets the user choose. Manual restore is a separate command.

**Decision for MadakeCAD.** No autosave indicator beyond the unsaved mark. After a crash, show 図面修復 with 保存済みの図面 and 自動保存された図面, with 日時. Add ファイル > バックアップから復元 for the .bak file.

## 10. Routing, tidy and circuit generation

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| ACADE | 回路図 > コンポーネントを挿入 > 回路ビルダ dropdown | 回路ビルダ (Circuit Builder) | 回路選択 dialog, then configure elements and insert. Saved circuits: 保存済み回路を挿入 | [ja (s)][E-cb], [commands][E-cmd], [panel][E-panel] |
| ACADE | 回路図 > コンポーネントを修正; 配線/線番を編集 | 位置合わせ, スクート, 配線ギャップを修正 | Manual, per selection. A "reroute all" command was not found | [ja][E-man], [ja][E-err] |
| EPLAN | Automatic | autoconnecting | Aligned connection points are connected automatically, so there is no reroute command in the sources read | [en (s)][P-auto] |
| EPLAN | ホーム > ページ > ページ マクロ > 挿入; window and symbol macros | ページ マクロ, ウィンドウ マクロ / シンボル マクロ | Pick a macro and place it | [ja][P-mac] |
| EPLAN | Cogineer, eBuild | Cogineer (s); eBuild not verified | Separate configurator products | [Cogineer (s)][P-cog] |
| DENKI | Auto drawing functions; ACAD-IO | 自動作図, IO図自動作成 | Generates drawings from data | [functions][D-base], [overview][D-rel] |
| KiCad | not verified | - | - | - |

**Majority pattern.** Generation from templates is offered as an insert command on the ribbon that opens a configuration dialog. Tidying is done by alignment commands on a selection.

**Decision for MadakeCAD.** Templates and drafts go in コンポーネントを挿入. Arrange is 位置合わせ in コンポーネントを編集. Reroute goes in 配線/線番を編集 and acts on the selection, or on the sheet when nothing is selected. Each is one undo step. The whole-sheet reroute has no precedent here, so keep it a secondary button.

## 11. Verification results and "not run" states

| Product | Location | Label ja / en | Interaction | Source |
|---|---|---|---|---|
| EPLAN | ツール > レビュー > メッセージ; ビュー > ナビゲーター > 開く > メッセージ管理 | メッセージ管理: 状態, カテゴリ, 番号, ページ, レイアウト スペース, DT, メッセージ テキスト, 完了 and others | Filter, プロジェクトのチェック, 移動 (グラフィックス), テーブル内で編集 | [ja][P-msg] |
| EPLAN | Categories | error, warning, note | Filter by category; 完了 marks resolved; F1 opens help for the message | [en (s)][P-chk] |
| ACADE | レポート > 回路図 > 監査 / 図面監査 | 監査, 図面監査 (Electrical Audit, Drawing Audit) | Error count, 詳細, ジャンプ or double-click, 無視としてマーク, 無視した問題を非表示, 書き出し | [ja][E-err] |
| KiCad | ERC dialog (top toolbar button) | Run ERC; Violations, Ignored Tests; errors, warnings, Exclusions | Counts and filter checkboxes at the bottom. Right-click: Exclude this violation, Change severity, Ignore all. Delete Marker, Save | [manual][K-ee] |
| DENKI | Check commands | 図面チェック, 呼合先一覧 | 図面チェック shows a result list | [functions][D-base], [2018][D-2018] |
| KiCad simulator | Simulation > Run Simulation | - | Failures are explained in the message output. Wording for failed or not-run states not verified | [manual][K-ee] |
| All | "Not evaluated" or "not run" states | not verified | - | - |

**Majority pattern.** A result list with severity, filter, jump-to-location, a way to suppress or complete an item, and export.

**Decision for MadakeCAD.** Columns: カテゴリ, 番号, ページ, 機器, メッセージ テキスト. Filters エラー, 警告, 注意 with counts. Double-click jumps. Provide 無視としてマーク, 無視した問題を非表示 and 書き出し. For 未実行 and 解析失敗, show a distinct state with the reason instead of "0 件". This last point is our own proposal because no precedent was verified.

## Sources

All accessed on 2026-12-25. Pages were read, except those marked (s), which were seen as a search-result excerpt only.

- https://help.autodesk.com/cloudhelp/2015/JPN/AutoCAD-Electrical/files/GUID-B81D27A9-EE78-4FCA-B4F4-74BE3012616B.htm
- https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-Electrical/files/GUID-B81D27A9-EE78-4FCA-B4F4-74BE3012616B.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-C30C4FB5-6ACA-4B67-8946-433097C6B441.htm
- https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-C30C4FB5-6ACA-4B67-8946-433097C6B441.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-1A9583B1-BE8D-4823-BF01-AB6B081719C5.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-3607387D-423E-4091-A2F2-733F5F7090FA.htm
- https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Electrical/files/GUID-3607387D-423E-4091-A2F2-733F5F7090FA.htm (s)
- https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-6F47B8CA-48DE-4543-8B6B-D1CF84DF52DE.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-33E21585-A333-42FF-AC86-9EE541B7FB77.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-FF4EBBDF-3143-4C3C-A999-5538F8361196.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-2343FAB6-7D7F-439E-A45F-CB1E9DE8719D.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-936BB8A9-9C01-4AC6-B833-CB97700A7203.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm
- https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-6D920D0D-A334-4889-88D8-A99750CCD25B.htm
- https://help.autodesk.com/cloudhelp/2020/JPN/AutoCAD-Electrical/files/GUID-AEBFA6B8-3ED3-4BAD-BCD0-9B399541A8BC.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-0E5E8F72-6D2D-4371-9C83-E8E60C214E42.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-6FA7EA84-AA87-4009-BDEB-10163DF4A1AF.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/userinterface_k_hintergrund.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/msgmanagementgui_d_meldungsverwaltung.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2026/Content/htm/egedgui_h_verbindungsstueckeeinfuegen.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/interruptionpointgui_h_abbruchstelleneinfuegen.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/potentialbrowsergui_h_pdpzeichnen.htm (s)
- https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/gededitgui_h_texte.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/gededitgui_h_elementedrehenspiegeln.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2.9/Content/htm/gededitgui_h_elementedrehenspiegeln.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/gededitgui_k_tastaturbefehle.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2026/Content/htm/connectionbrowsergui_h_definitionspunktezeichnen.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/gededitgui_h_zoom.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/gededitgui_k_tastaturbefehle.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_seitenanlegen.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_seitennummerieren.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2023/Content/htm/pagebrowsergui_h_seitenkopieren.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_eigenschaftenbearbeiten.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2022/Content/htm/multipleselection_k_prinzip.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/functiondatagridgui_h_tabellarischbearbeiten.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2027/Content/htm/errorhelp_k_start.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/bakrestoredlggui_h_projektewiederherstellen.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/connectionbrowsergui_k_prinzipverbindungen.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2022/Content/htm/macrosgui_h_makrosauswaehlen.htm
- https://www.eplan.help/help/cogineercloud/en-us/Content/htm/cogineer_d_mtypical_edit.htm (s)
- https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/msgmanagementgui_h_prueflauf.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-66E7DB72-B2A7-4166-9970-9E19CC06F739.htm
- https://help.autodesk.com/cloudhelp/2024/JPN/AutoCAD-Core/files/GUID-17225A0F-7A50-41B9-8404-7D415518DEFB.htm
- https://help.autodesk.com/cloudhelp/2023/JPN/AutoCAD-DidYouKnow/files/GUID-94C065AB-FF9E-4752-B778-23D2FBB87E18.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-0AA644F1-1165-492F-A4D1-3EDA8598C644.htm
- https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Palettes-will-not-display-in-AutoCAD.html (s)
- https://help.autodesk.com/cloudhelp/2023/JPN/AutoCAD-DidYouKnow/files/GUID-BE77D014-8D90-45C8-A55E-5609062E3E0F.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-LT/files/GUID-581EC8CE-F025-4EE4-8449-BA739C7FC275.htm
- https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Understanding-AutoCAD-backup-and-autosave-files.html (s)
- https://help.autodesk.com/cloudhelp/2022/JPN/AutoCAD-Core/files/GUID-3F8671B7-B5E7-4092-96C7-C7C330E6C06C.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-693352C5-E324-4827-A435-49B07E089893.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-LT/files/GUID-F930FDF6-0AAB-439E-8D14-6AC90BC4596F.htm
- https://www.alfatech.jp/products/acad-denki/baseFunction.html
- https://www.cadjapan.com/products/items/acad_denki/function.html
- https://kbconsul.net/acad-denki/acad-denki-func/
- https://www.alfatech.jp/global-image/units/upfiles/8078-1-20170718160102.pdf
- https://www.ige-xao.com/wp-content/uploads/SEE_Electrical_V8R2_IEC_Tutorial.pdf
- https://docs.kicad.org/9.0/ja/eeschema/eeschema.html
- https://docs.kicad.org/9.0/ja/kicad/kicad.html
- https://docs.kicad.org/doxygen/dialog__autosave__recovery_8cpp_source.html

[E-rib]: https://help.autodesk.com/cloudhelp/2015/JPN/AutoCAD-Electrical/files/GUID-B81D27A9-EE78-4FCA-B4F4-74BE3012616B.htm
[E-ribE]: https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-Electrical/files/GUID-B81D27A9-EE78-4FCA-B4F4-74BE3012616B.htm
[E-tee]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-C30C4FB5-6ACA-4B67-8946-433097C6B441.htm
[E-teeE]: https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-C30C4FB5-6ACA-4B67-8946-433097C6B441.htm
[E-arrow]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-1A9583B1-BE8D-4823-BF01-AB6B081719C5.htm
[E-man]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-3607387D-423E-4091-A2F2-733F5F7090FA.htm
[E-manE]: https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Electrical/files/GUID-3607387D-423E-4091-A2F2-733F5F7090FA.htm
[E-ins]: https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-6F47B8CA-48DE-4543-8B6B-D1CF84DF52DE.htm
[E-cmd]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-33E21585-A333-42FF-AC86-9EE541B7FB77.htm
[E-wt]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-FF4EBBDF-3143-4C3C-A999-5538F8361196.htm
[E-wtd]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-2343FAB6-7D7F-439E-A45F-CB1E9DE8719D.htm
[E-wire]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-936BB8A9-9C01-4AC6-B833-CB97700A7203.htm
[E-pm]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm
[E-pmE]: https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm
[E-tb]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-6D920D0D-A334-4889-88D8-A99750CCD25B.htm
[E-cb]: https://help.autodesk.com/cloudhelp/2020/JPN/AutoCAD-Electrical/files/GUID-AEBFA6B8-3ED3-4BAD-BCD0-9B399541A8BC.htm
[E-panel]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-0E5E8F72-6D2D-4371-9C83-E8E60C214E42.htm
[E-err]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-6FA7EA84-AA87-4009-BDEB-10163DF4A1AF.htm
[P-ui]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/userinterface_k_hintergrund.htm
[P-msg]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/msgmanagementgui_d_meldungsverwaltung.htm
[P-tee]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2026/Content/htm/egedgui_h_verbindungsstueckeeinfuegen.htm
[P-int]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/interruptionpointgui_h_abbruchstelleneinfuegen.htm
[P-pdp]: https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/potentialbrowsergui_h_pdpzeichnen.htm
[P-text]: https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/gededitgui_h_texte.htm
[P-rot]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/gededitgui_h_elementedrehenspiegeln.htm
[P-rot29]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2.9/Content/htm/gededitgui_h_elementedrehenspiegeln.htm
[P-rotE]: https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/gededitgui_k_tastaturbefehle.htm
[P-cdp]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2026/Content/htm/connectionbrowsergui_h_definitionspunktezeichnen.htm
[P-zoom]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/gededitgui_h_zoom.htm
[P-zoomE]: https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/gededitgui_k_tastaturbefehle.htm
[P-new]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_seitenanlegen.htm
[P-num]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_seitennummerieren.htm
[P-copy]: https://www.eplan.help/en-us/infoportal/content/Plattform/2023/Content/htm/pagebrowsergui_h_seitenkopieren.htm
[P-prop]: https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_eigenschaftenbearbeiten.htm
[P-multi]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2022/Content/htm/multipleselection_k_prinzip.htm
[P-table]: https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/functiondatagridgui_h_tabellarischbearbeiten.htm
[P-sys]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2027/Content/htm/errorhelp_k_start.htm
[P-rest]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/bakrestoredlggui_h_projektewiederherstellen.htm
[P-auto]: https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/connectionbrowsergui_k_prinzipverbindungen.htm
[P-mac]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2022/Content/htm/macrosgui_h_makrosauswaehlen.htm
[P-cog]: https://www.eplan.help/help/cogineercloud/en-us/Content/htm/cogineer_d_mtypical_edit.htm
[P-chk]: https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/msgmanagementgui_h_prueflauf.htm
[A-zoom]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-66E7DB72-B2A7-4166-9970-9E19CC06F739.htm
[A-nav]: https://help.autodesk.com/cloudhelp/2024/JPN/AutoCAD-Core/files/GUID-17225A0F-7A50-41B9-8404-7D415518DEFB.htm
[A-prop]: https://help.autodesk.com/cloudhelp/2023/JPN/AutoCAD-DidYouKnow/files/GUID-94C065AB-FF9E-4752-B778-23D2FBB87E18.htm
[A-prop2]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-0AA644F1-1165-492F-A4D1-3EDA8598C644.htm
[A-unk]: https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Palettes-will-not-display-in-AutoCAD.html
[A-bal]: https://help.autodesk.com/cloudhelp/2023/JPN/AutoCAD-DidYouKnow/files/GUID-BE77D014-8D90-45C8-A55E-5609062E3E0F.htm
[A-auto]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-LT/files/GUID-581EC8CE-F025-4EE4-8449-BA739C7FC275.htm
[A-autoM]: https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Understanding-AutoCAD-backup-and-autosave-files.html
[A-rec]: https://help.autodesk.com/cloudhelp/2022/JPN/AutoCAD-Core/files/GUID-3F8671B7-B5E7-4092-96C7-C7C330E6C06C.htm
[A-rec2]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-693352C5-E324-4827-A435-49B07E089893.htm
[A-bak]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-LT/files/GUID-F930FDF6-0AAB-439E-8D14-6AC90BC4596F.htm
[D-base]: https://www.alfatech.jp/products/acad-denki/baseFunction.html
[D-rel]: https://www.cadjapan.com/products/items/acad_denki/function.html
[D-kb]: https://kbconsul.net/acad-denki/acad-denki-func/
[D-2018]: https://www.alfatech.jp/global-image/units/upfiles/8078-1-20170718160102.pdf
[S-tut]: https://www.ige-xao.com/wp-content/uploads/SEE_Electrical_V8R2_IEC_Tutorial.pdf
[K-ee]: https://docs.kicad.org/9.0/ja/eeschema/eeschema.html
[K-main]: https://docs.kicad.org/9.0/ja/kicad/kicad.html
[K-rec]: https://docs.kicad.org/doxygen/dialog__autosave__recovery_8cpp_source.html
[K-recS]: https://docs.kicad.org/doxygen/dialog__autosave__recovery_8cpp_source.html
