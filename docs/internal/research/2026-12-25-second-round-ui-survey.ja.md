# UI調査 第2回 (画面27から31)

日付: 2026-12-25 · 英語版 (正): [2026-12-25-second-round-ui-survey.md](2026-12-25-second-round-ui-survey.md)

## 目的

このメモは、`design/opendesign/screens/27` から `31` の5つのデザイン案の出典を記録します。

表の読み方は次のとおりです。

- 印のないリンクは、ページを取得して読んだものです。
- (s) の付いたリンクは、検索結果の抜粋だけを確認したものです。正確な文言を使う前に確認してください。
- 「未確認」は出典が見つからなかったことを示します。機能がないという意味ではありません。

## 27. メッセージの一覧

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [EPLAN メッセージ管理](https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/msgmanagementgui_d_meldungsverwaltung.htm) | メッセージの表、フィルタ、表示中のメッセージを削除する右クリックの操作 | 重要度の絞り込みとクリアを持つ表にします |
| [EPLAN システムメッセージ](https://eplan.help/en-us/Infoportal/Content/Plattform/2.8/Content/htm/errorhelp_k_start.htm) (s) | 図面の検査結果とは別の、実行時のメッセージの記録。重要度の区分があります | 検証結果とは別の一覧にします |
| [AutoCAD COPYHIST](https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-LT/files/GUID-2B86E8F7-B846-4113-B9EE-1F5010A8515D.htm) (s) | コマンド履歴をクリップボードへコピーできます | 1行と、表示中の全行をコピーできるようにします |
| [VS Code 1.21 リリースノート](https://code.visualstudio.com/updates/v1_21) (s) | ステータスバーの項目から通知の一覧を開きます。件数を表示します | ステータスバーから開きます。未読のエラー件数を表示します |
| KiCad の ERC ダイアログ ([第1回の調査](2026-12-25-ui-reference-survey.ja.md)) | 重要度のチェックで絞り込みます | 画面06と同じく、重要度のバッジを絞り込みのボタンにします |

VS Code の通知一覧の消去と、出力パネルからのコピーは未確認です。

## 28. 電線品番表

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [AutoCAD Electrical Create/Edit Wire Type](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-2343FAB6-7D7F-439E-A45F-CB1E9DE8719D.htm) | Used、Wire Color、Size の列を持つ表、セルの直接編集、Import、Remove Layer | 使用中の列、線色、線径、読み込み、行の削除を持つ編集できる表にします |
| [AutoCAD Electrical 電線タイプの操作](https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-FF4EBBDF-3143-4C3C-A999-5538F8361196.htm) (s) | 空の行に入力して追加します | 行を追加するボタンにします (アプリの既存の表の形) |

CSVの列と、最初に一致した行を使う規則は、ほかの製品ではなく `madake-core/src/wire_parts.rs` に合わせます。
入口: ACADE は電線タイプを回路図のタブに置くため、ボタンは「回路図」タブに置きます。

## 29. 部品の3Dモデル

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [SOLIDWORKS Electrical 製造元部品のプロパティ](https://help.solidworks.com/2022/english/swelec/DialogPartProperties.htm) (s) | カタログの部品が、3Dレイアウト用の「3D part」の欄を持ちます | 図面ではなく、部品DBの型番にモデルを登録します |

SOLIDWORKS の欄の名前とファイル選択の動きは未確認です (取得したページに本文がありませんでした)。
対応する形式は `freecad-addon/madakecad_link/linking.py` (`MODEL_EXTENSIONS`、`FCSTD_EXTENSIONS`) に合わせます。

## 30. エージェントの会話の削除

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [VS Code チャットセッションの管理](https://code.visualstudio.com/docs/chat/chat-sessions) | セッションを右クリックして Delete を選びます。削除は元に戻せません | 右クリックメニューと、行のごみ箱を置きます |
| [ChatGPT チャットの削除とアーカイブ](https://help.openai.com/en/articles/8809935) | 1件の削除は確認のあとに実行します。全件の削除もあり、確認を表示します。復元はできません | 両方を置き、それぞれ確認を表示します |

VS Code の全件削除は未確認です。

## 31. 盤レイアウトシートの尺度

| 出典 | 取り入れた点 | 決定 |
|---|---|---|
| [EPLAN ページの尺度](https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/gededitgui_k_seitenmassstab.htm) | 尺度はグラフィックと取付板のページのプロパティです。寸法値は尺度で変わりません | 盤レイアウトシートの属性にします。寸法値は実寸のままです |
| [AutoCAD Electrical 盤図面の設定](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Electrical/files/GUID-9DFEB04A-28A9-4DB6-89FB-E7E585D9D427.htm) | フットプリントの挿入時に尺度の係数をかけます | 採用しません。シートではなく、描く部品の大きさが変わるためです |
| [JIS Z 8314:1998 の表 (二次資料)](https://www.natuo.com/jiskikakutasirilyou/jiskikakutasirilyou3/jiskikakutasirilyou3meinn12301.html) (s) | 推奨の縮尺は 1:2、1:5、1:10、1:20、1:50、1:100 以降、現尺は 1:1、表記は A:B です | 1:1、1:2、1:5、1:10、1:20 を選択できるようにします |

尺度の系列は、規格の本文では確認していません。
