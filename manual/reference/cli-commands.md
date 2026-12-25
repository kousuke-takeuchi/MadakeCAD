# madakeコマンド一覧

`madake` コマンドのすべてのサブコマンドです。インストール方法は {doc}`/how-to/automation/cli` を参照してください。

## 共通

```text
madake [--port <番号>] [--json] <サブコマンド>
```

| オプション | 既定値 | 内容 |
|---|---|---|
| `--port <PORT>` | 9310 | アプリのポートです。 |
| `--json` | なし | 結果をJSONで出力します。 |
| `-h`、`--help` | | 使い方を表示します。 |
| `-V`、`--version` | | バージョンを表示します（`madake` の直後に指定）。 |

| 終了コード | 意味 |
|---|---|
| 0 | 成功しました。 |
| 1 | 接続、実行、ファイル、JSON、オプションの組み合わせのエラーです。`draft-check` の不一致も1です。 |
| 2 | コマンドの書き方の誤りです（知らないオプション、必須の引数の不足など）。 |

エラーの内容は標準エラー出力に表示します。`draft-check` の結果は、不一致でも標準出力に表示します。

ファイルの場所は、`exec` と `draft` の依頼ファイル以外は、絶対パスで指定してください。`draft-check` の元の図面は、相対パスも使えます。

## status

接続を確認し、図面の概要を表示します。

```bash
madake status
```

| 項目 | 内容 |
|---|---|
| オプション | 共通のみ |
| 出力 | 接続、プロジェクト、リビジョン、シート、エンティティ（要素の数）、undo / redo（元に戻すとやり直しの可否） |
| 終了コード | 0、1、2 |

## project

プロジェクトのシートと電線品番を表示します。

```bash
madake project
```

| 項目 | 内容 |
|---|---|
| オプション | 共通のみ |
| 出力 | シートID、名前、用紙、向き、シンボル、配線、接続点、ラベル、テキストの数の表。電線品番がある場合は、その表 |
| 終了コード | 0、1、2 |

## netlist

ネットの一覧を表示します。

```bash
madake netlist --sheet <シートID>
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 既定は先頭のシートです。 |
| 出力 | ネット数と、ネット、ピン数、配線数、接続の表。ネットがない場合は「ネットがありません。」 |
| 終了コード | 0、1、2 |

## verify

図面を検証します。

```bash
madake verify
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 既定は全シートです。 |
| 出力 | 「検証結果: エラー N / 警告 N / 情報 N」と一覧。問題がない場合は「問題は見つかりませんでした。」 |
| 終了コード | 問題が見つかっても0です。実行できない場合は1です。 |

## parts

部品DBを検索します。

```bash
madake parts DEMO --category relay
```

| 項目 | 内容 |
|---|---|
| `[QUERY]` | 型番、名称、メーカーの部分一致です。既定は全件です。 |
| `--category <CATEGORY>` | 分類の完全一致です。既定はすべての分類です。 |
| 出力 | 件数と、型番、メーカー、名称、シンボル、定格電圧、定格電流の行。該当がない場合は「該当する部品がありません。」 |
| 終了コード | 0、1、2 |

## sim

直流の電圧と電流を計算します。ngspiceが必要です。

```bash
madake sim --open PB2 --short P24
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 既定は先頭のシートです。 |
| `--open <REF,...>` | 開路にするスイッチと接点です。既定はなしです。 |
| `--set <REF.ATTR=VALUE>` | 属性の置き換えです。繰り返し指定できます。既定はなしです。 |
| `--short <NET,...>` | 接地へ短絡させるネットです。繰り返し指定できます。既定はなしです。 |
| `--case <NAME\|ID>` | 計算ケースです。既定はなしです。 |
| 出力 | DC動作点、ネット電圧、部品電流、注意、定格超過 |
| 終了コード | 0、1、2 |

## reroute

配線を引き直します。

```bash
madake reroute --net P24
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 既定は先頭のシートです。 |
| `--net <NAME>` | 繰り返し指定できます。既定は全ネットです。 |
| 出力 | 引き直したネット、整い具合と配線長の前後、そのままのネットと理由 |
| 終了コード | 0、1、2 |

## arrange

部品を並べ直します。

```bash
madake arrange --channel 10
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 既定は先頭のシートです。 |
| `--channel <MM>` | 既定は8です。2.5から50です。 |
| 出力 | 動かした数、列と行、引き直したネット数、ラベルでつないだ配線、整い具合、配線長、大きさ |
| 終了コード | 0、1、2 |

## draft

機能シートを下書きします。

```bash
madake draft demo-draft.json
```

| 項目 | 内容 |
|---|---|
| `<FILE>` | 依頼ファイルです（必須）。項目は {doc}`/how-to/automation/cli-draft` を参照してください。 |
| 出力 | シートID、機器とピンの数、配線したネット数、ラベルを付けたネット、電源と接地の印の数、載せなかったピン、整い具合 |
| 終了コード | 0、1、2 |

## draft-check

下書きと元の図面のつながりを検算します。

```bash
madake draft-check demo-conveyor.mdkproj --ignore X1
```

| 項目 | 内容 |
|---|---|
| `<SOURCE>` | 元の図面の `.mdkproj` です（必須）。 |
| `--ignore <REF>` | 比較から除外する参照記号です。繰り返し指定できます。既定はなしです。 |
| 出力 | 合否と一致したネット数、不一致の内容 |
| 終了コード | つながりが一致し、ラベルのはみ出しもなければ0。それ以外は1です。 |

## export

図面と帳票を書き出します。

```bash
madake export wire-list ~/madakecad-demo/wires.csv
```

| 項目 | 内容 |
|---|---|
| `<KIND>` | `svg`、`pdf`、`dxf`、`kicad`、`pdf-book`、`bom`、`wire-list`（`from-to`）、`terminal-chart`、`terminal-diagram`、`xref-table`（`xref`）、`plc-io`（`plc`）、`panel-placement`（`panel`）、`cable-list`（`cables`）、`panel-wiring`（必須） |
| `<PATH>` | 保存先です（必須）。 |
| `--sheet <ID>` | `svg`、`pdf`、`dxf`、`kicad` の対象です。既定は先頭のシートです。帳票では `--terminal` と併用して、端子台を探すシートを指定します。`pdf-book` では使いません。 |
| `--terminal <REF\|ID>` | `terminal-chart`、`terminal-diagram` の対象を1台に限定します。既定は全台です。 |
| `--format <csv\|pdf>` | 帳票の形式です。既定は拡張子が `.pdf` ならPDF、それ以外はCSVです。 |
| `--reports <KIND,...>` | `pdf-book` に付ける帳票です。`wire-list`、`terminal-chart`、`terminal-diagram`、`bom`、`xref`、`plc-io`、`panel-placement`、`cable-list`、`panel-wiring` を指定できます。既定はなしです。 |
| `--no-cover` | `pdf-book` の表紙を付けません。既定は表紙ありです。 |
| 出力 | 書き出し先。`pdf-book` はページ数、帳票は行数またはページ数。DXFとKiCadは内容の件数と、書き出せなかったもの |
| 終了コード | 0、1、2 |

## terminals

端子台の一覧を表示します。

```bash
madake terminals
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 既定はプロジェクト全体です。 |
| 出力 | 台数と、参照記号、極数、段数、型番、ジャンパ、シート、entity id（要素のID）の表。ない場合は「端子台がありません。」 |
| 終了コード | 0、1、2 |

## save

プロジェクトを保存します。

```bash
madake save ~/madakecad-demo/backup.mdkproj
```

| 項目 | 内容 |
|---|---|
| `<PATH>` | 保存先です（必須）。 |
| 出力 | 「保存しました: 」と保存先 |
| 終了コード | 0、1、2 |

## open

プロジェクトを開きます。KiCadとDXFの読み込みもできます。

```bash
madake open ~/madakecad-demo/demo-import.dxf --wire-layer WIRES
```

| 項目 | 内容 |
|---|---|
| `<PATH>` | `.mdkproj`、`.kicad_sch`、`.dxf` のファイルです（必須）。 |
| `--wire-layer <LAYER,...>` | DXFだけで使えます。既定は名前に `WIRE` を含むレイヤーです。 |
| 出力 | 「読み込みました: 」と場所。KiCadとDXFは、件数、スキップした内容、注意 |
| 終了コード | 0、1、2 |

## renumber

線番を自動で振ります。

```bash
madake renumber --mode append --start 1
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 既定はプロジェクト全体です。 |
| `--mode <append\|renumber>` | 既定は `append` です。 |
| `--start <START>` | 既定は1です。 |
| `--fixed <FIXED>...` | この実行で変更しない線番です。空白かカンマで区切ります。 |
| 出力 | 線番を書いた配線の本数。変更がない場合はその旨 |
| 終了コード | 0、1、2 |

## exec

編集コマンドの配列を実行します。

```bash
madake exec demo-commands.json
```

| 項目 | 内容 |
|---|---|
| `<FILE>` | コマンドの配列のJSONファイルです（必須）。 |
| 出力 | 実行した件数、リビジョン、変更した件数 |
| 終了コード | 0、1、2 |

## undo

直前の編集を元に戻します。

```bash
madake undo
```

| 項目 | 内容 |
|---|---|
| オプション | 共通のみ |
| 出力 | 「元に戻しました (revision N, 変更 N 件)」。対象がない場合は「元に戻せる操作がありません。」 |
| 終了コード | 0、1、2 |

## redo

元に戻した編集をやり直します。

```bash
madake redo
```

| 項目 | 内容 |
|---|---|
| オプション | 共通のみ |
| 出力 | 「やり直しました (revision N, 変更 N 件)」。対象がない場合は「やり直せる操作がありません。」 |
| 終了コード | 0、1、2 |
