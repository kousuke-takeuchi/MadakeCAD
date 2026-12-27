# 再設計の画面の調査 (画面 32 から 37)

日付: 2026-12-27 · 英語版 (正): [2026-12-27-redesign-screens-survey.md](2026-12-27-redesign-screens-survey.md)

## 目的

`design/opendesign/screens/32` から `37` の設計案の出典を記録します。

表の読み方は次のとおりです。

- ACADE は AutoCAD Electrical です。
- 印のないリンクは、ページを取得して読んだものです。
- (s) の付いたリンクは、検索結果の抜粋だけを確認したものです。正確な文言を使う前に確認してください。
- 「未確認」は出典が見つからなかったことを示します。機能がないという意味ではありません。

## 32. デバイスの参照記号、重複、番号の振り直し

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [ACADE コンポーネントを挿入/編集](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-DD7E092D-852F-42D8-A789-CC38914275CE.htm) | タグの欄と「確定」のチェック。使用中のタグには警告と空いているタグを表示。変更後に関連するシンボルを更新するかを確認 | 既定でデバイスの全シンボルに適用。使用中の参照記号は適用せず、空いている番号を示す |
| [ACADE コンポーネントの再タグ付け](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-3BAD785F-BE0E-4F45-AB5A-92793858FF49.htm) | 対象は単体、グループ、図面、プロジェクト。確定したタグは変更しない | 対象はプロジェクト全体、現在のシート、選択した部品。確定した参照記号は「変更なし」で表示 |
| [EPLAN 番号付け: 結果のプレビュー](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/offlinenumerationgui_d_ergebnisvorschau.htm) | エラー、名前、新しいタグ、配置の表。新しいタグは編集でき、エラーの欄は赤 | 実行前に同じ構成の表を表示 |
| [ACAD-DENKI 基本機能](https://www.alfatech.jp/products/acad-denki/baseFunction.html) | 入力時の重複チェック。一括変更で、ほかのページのコイルと接点も変更 | 国内製品でも同じ動作であることを確認 |
| [ACADE 図面監査](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-7CA879C4-035D-4475-9BD9-2299F1A11F98.htm) | 重複するコンポーネントの一覧 | 旧形式の図面の重複は、検証結果に表示 |

## 33. 線番

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [ACADE 確定線番](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-1EE5717A-2D0F-49E0-AC48-A5665252C952.htm) | 線番確定。確定した線番は、再実行しても変わらない | 採番で変わらない線番を「確定」と呼ぶ |
| [EPLAN 接続の番号付け](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/wirenumberinggui_d_verbnumbezeichnen.htm) | 上書き: すべて / 手動設定を除く / なし。開始値と増分。重複を許可しない範囲。手動設定の印 | 3 つの方法を同じ区分で用意。入力した線番の状態を「手動」と呼ぶ |
| [ACADE 配線のタグ付け](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-4104A28D-6112-4DB5-87E4-870817956BF6.htm) | 対象はプロジェクト全体、図面全体、個別に選択 | 対象はプロジェクト全体、現在のシート、選択した配線 |
| [ACADE 線番タブ](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-8395DE54-9DA0-45E6-9791-1B3CADAFDA5D.htm) | 形式、連番、増分、除外、配線ごとの表示 | 書式の設定の欄の構成 |
| [ACADE 線番の概要](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-33962B71-757A-45B4-8B69-06E8E2F12EDA.htm) | シート番号と連番を組み合わせた形式 (例: 02-100) | シート番号を使うプリセット |
| [EPLAN 番号付けフォーマット](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/offlinenumerationgui_d_nummerierungsformate.htm) | スキーム、利用可能な書式要素、選択した書式要素 | プリセットと書式要素の並び。一覧を 2 つ並べず、1 行にする |
| [EPLAN 連番フォーマット](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/wirenumberinggui_d_formatzaehler.htm) | 最小桁数、充てん文字、ページごとのリセット | 桁数と、番号を最初に戻す範囲 |
| [ACAD-DENKI 基本機能](https://www.alfatech.jp/products/acad-denki/baseFunction.html) | 既存の線番を残すか消すかの選択。重複と異線番のチェック | 重複と、1 つのネットに 2 つの線番がある警告 |
| [SOLIDWORKS Electrical の番号付け](https://help.solidworks.com/2022/English/swelec/NumberingParameters.htm) (s) | 等電位ごと、または電線ごとの番号 | 接続ごとの採番は後の段階とし、画面に表示しない |

## 34. 電気特性

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [ACADE コンポーネントを挿入/編集](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-DD7E092D-852F-42D8-A789-CC38914275CE.htm) | 「定格」の欄と既定値 | 検査で使う値だけを表示 |
| [EPLAN 機能テンプレート](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/articlesgui_r_funktionsschablone.htm) | 部品のデータが機能の値を持つ | 部品DBの値には、出所を表示 |

## 35. 接続

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [ACADE 配線の接続シーケンスを編集](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-FF19EF8A-1A80-499A-BFAE-E85B1472D923.htm) | 一覧と「上へ移動」「下へ移動」。端子の内側と外側。すべて除去 | 一覧と移動のボタン。図面の順に戻す操作 |
| [EPLAN 接続プロパティ](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/connectionbrowsergui_k_verbindungseigenschaften.htm) | ソースとターゲット。両端のワイヤ終端処理とストリップ長。断面積 | From と To のそれぞれに端末処理とストリップ長 |
| [EPLAN ネットベース接続](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/netbasedwires_k_prinzip.htm) | ネット内の順序を、作図後にダイアログで設定 | 同じ方式。図面がネットを決め、ダイアログが順序を決める |
| [ACAD-DENKI Wiring Plan](https://www.alfatech.jp/products/acad-wp/function2.html) | FromTo、圧着端子サイズ、マークチューブ | From-To と、端末処理の品番 |

## 36. デバイスの機能と位置、参照記号の形式

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [EPLAN デバイスタグの構成](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/devicetaggui_k_aufbauvonbm.htm) | = 機能観点、+ 位置観点、- DT | 「機能 (=)」「位置 (+)」。記号を必ず添える |
| [ACADE コンポーネント タブ](https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-A9B7EC68-7A3C-4CEE-82C3-670D4B0BD09D.htm) | タグ形式、装置/ロケーションを組み合わせたモード、図面の既定と同じ値の省略 | プロジェクトの設定とプレビュー |

## 37. シートの操作と、旧形式のファイルを開いた後の確認

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [EPLAN ページの番号付け](https://www.eplan.help/ja-jp/Infoportal/Content/Plattform/2025/Content/htm/pagebrowsergui_h_seitennummerieren.htm) | その場で名前を変更し、Enter で確定 | 画面 03 と同じ動作 |
| [SOLIDWORKS の旧バージョンの確認](https://help.solidworks.com/2025/English/SolidWorks/Sldworks/r_previous_release_check_dialog_box.htm) (s) | 確認が必要な項目を一覧で表示するダイアログ | 一覧のダイアログを 1 回だけ表示 |

## 未確認

- ECAD DCX と SEE Electrical のヘルプ: 読めるページが見つからず、製品紹介のページだけを確認した。
- EPLAN の技術データの欄の名前、JIS C 0452-1 と JIS C 2805 の用語: 資料を読めなかった。
- 端末処理の名前 (棒端子、棒端子 (2線用)、丸形端子、Y形端子): 部品メーカーと商社の検索結果の抜粋だけを確認した (s)。
- ファイル変換後の確認項目の一覧の日本語の表現: 出典なし。
