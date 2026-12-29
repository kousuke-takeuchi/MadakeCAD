# 帳票を出力する

図面の内容を集計して、14種類の帳票をCSVまたはPDFに書き出せます。帳票は書き出すたびに図面から作成します。帳票の内容を直接編集することはできません。

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

## 帳票の種類

帳票のボタンは、主に［レポート］タブにあります。盤の帳票は［パネル］タブにあります。

```{image} /_images/reports-index-ribbon.png
:alt: ［レポート］タブのリボン。帳票、端子台、PLC I/O、出力のボタンが並びます。
```

| 帳票 | 開く操作 | 出力形式 |
|---|---|---|
| From-To電線リスト | ［レポート］タブ＞［From-To電線リスト］ | CSV、PDF |
| 端子台チャート | ［レポート］タブ＞［端子台チャート］ | CSV、PDF |
| 端子接続図 | ［レポート］タブ＞［端子接続図］ | PDF |
| 部品表 (BOM) | ［レポート］タブ＞［部品表 (BOM)］ | CSV、PDF |
| ケーブル一覧 | ［レポート］タブ＞［ケーブル一覧］ | CSV、PDF |
| クロスリファレンス表 | ［レポート］タブ＞［クロスリファレンス表］ | CSV、PDF |
| PLC I/Oレポート | ［レポート］タブ＞［PLC I/Oレポート］ | CSV、PDF |
| 盤内部品配置表 | ［パネル］タブ＞［配置表］ | CSV、PDF |
| 盤内配線図 | ［パネル］タブ＞［盤内配線図］ | CSV、PDF |
| 負荷・電圧降下一覧 | ［帳票の生成］の画面の［帳票:］ | CSV、PDF |
| 保護機器一覧 | ［帳票の生成］の画面の［帳票:］ | CSV、PDF |
| ハーネス表 | ［帳票の生成］の画面の［帳票:］ | CSV、PDF |
| マークチューブデータ | ［帳票の生成］の画面の［帳票:］ | CSV、PDF |
| 電線切断リスト | ［帳票の生成］の画面の［帳票:］ | CSV、PDF |

［帳票の生成］の画面の［帳票:］で、帳票の種類を切り替えられます。

## 出力形式の違い

| 形式 | 内容 |
|---|---|
| CSV | UTF-8（BOM付き）のカンマ区切りテキスト。セルの内容をすべて出力 |
| 図面シート (PDF) | 図枠と表題欄が付いたA4横のページ。行が多い場合は自動で複数ページに分割 |

:::{warning}
PDFの帳票は、列の幅に収まらない文字を省略して末尾を「…」にします。すべての内容が必要な場合はCSVで書き出してください。
:::

CSVはBOM付きのため、Excelで開いても文字化けしません。

## CSVの先頭の「'」

表計算ソフトは、`=`、`+`、`-`、`@` で始まるセルを数式として実行する場合があります。これを防ぐため、CSVの帳票では、該当するセルの先頭に「'」を付けて出力します。

「+24V」や「-0.3sq」のように記号の後が数字で始まる値と、「-」だけのセルには付けません。条件の詳細は{doc}`/reference/file-formats`を参照してください。

:::{warning}
数式ではない「+P24」や「-K1」などの名前には「'」が付きます。CSVをほかのシステムに取り込む場合は、先頭の「'」を確認してください。
:::

```{toctree}
:maxdepth: 1

wire-list
terminal-chart
terminal-diagram
bom
cable-list
xref-table
plc-io
panel-placement
panel-wiring
load-table
protection-table
harness
mark-tubes
wire-cut
pdf-book
```

## テストケース

```{testcase-links} TC-REPORT-014 TC-REPORT-015
```
