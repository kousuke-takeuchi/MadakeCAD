# madakeコマンド一覧

`madake` コマンドのすべてのサブコマンドです。インストール方法は {doc}`/how-to/automation/cli` を参照してください。

## 共通

```text
madake [--port <番号>] [--json] [--lang <言語>] <サブコマンド>
```

| オプション | 既定値 | 内容 |
|---|---|---|
| `--port <PORT>` | 9310 | アプリのポートです。 |
| `--json` | なし | 結果をJSONで出力します。 |
| `--lang <LANG>` | `ja` | 表示と書き出すファイルの言語を指定します。`ja`は日本語、`en`は英語です。 |
| `-h`、`--help` | | 使い方を表示します。 |
| `-V`、`--version` | | バージョンを表示します（`madake` の直後に指定）。 |

`--lang en` を指定すると、結果、表、警告、エラー、`--help` が英語になります。`madake export` で書き出す帳票と図面では、見出しと標準の線色の名前が英語になります。`--json` を付けた場合は、出力も書き出すファイルも日本語のままです。終了コードは変わりません。このページで引用している表示の文言は、`--lang` を指定しない場合の日本語のものです。

アプリから受け取る文章の一部は、`--lang en` でも日本語で表示されることがあります。電位の食い違い、読み込みと書き出しの注意、アプリが返すエラーの内容が該当します。

| 終了コード | 意味 |
|---|---|
| 0 | 成功しました。 |
| 1 | 接続、実行、ファイル、JSON、オプションの組み合わせのエラーです。`draft-check` の不一致も1です。 |
| 2 | コマンドの書き方の誤りです（知らないオプション、必須の引数の不足など）。 |

エラーの内容は標準エラー出力に表示します。`draft-check` の結果は、不一致でも標準出力に表示します。

ファイルの場所は、絶対パスと相対パスのどちらでも指定できます。相対パスは、コマンドを実行したフォルダから解釈します。依頼ファイルの中の `source_path` に書いた相対パスは、依頼ファイルのフォルダから解釈します。

## status

接続を確認し、図面の概要を表示します。

```bash
madake status
```

| 項目 | 内容 |
|---|---|
| オプション | 共通のみ |
| 出力 | 接続、プロジェクト、ファイル（保存先。未定の場合は「(保存先なし)」）、未保存の変更（あり、なし）、リビジョン、シート、エンティティ（要素の数）、undo / redo（元に戻すとやり直しの可否） |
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

## connections

接続の一覧を表示します。

```bash
madake connections --device TB1
```

| 項目 | 内容 |
|---|---|
| `--device <TAG>`、`--strip <TAG>`、`--cable <TAG>`、`--net <NAME>` | 一覧を絞り込みます。`--net`はネットラベル名か線番です。 |
| 出力 | 接続数と、From、To、線色、sq、芯、長さ、端末処理の表。接続がないデータがある場合は件数 |
| 終了コード | 0、1、2 |

行の順は図面の内容だけで決まります。配線とケーブルの芯の接続（読み順で最初の端子からたどる順）の後に、端子台のジャンパ、嵌合したコネクタの内部の接続が並びます。接続がないデータは端子の番号の順です。

## potentials

ネットの電位の一覧と、電位の食い違いを表示します。

```bash
madake potentials
```

| 項目 | 内容 |
|---|---|
| 出力 | ネット名、種類、極と相、公称電圧、系統、判断の根拠、供給元の表。続けて食い違いのメッセージを表示します。 |
| `--json` | ネットラベル、電源の印、接地の印の`sheet_id`と`entity_id`を含みます。 |

## potential-set

ネットラベル、電源の印、接地の印のどれかに、電位を指定します。元に戻すことができます。

```bash
madake potential-set <シートID> <要素ID> --kind dc --volts 24 --pole plus
madake potential-set <シートID> <要素ID> --clear
```

| 項目 | 内容 |
|---|---|
| `--kind` | `dc`（直流）、`ac`（交流）、`pe`（保護接地）、`signal`（信号）、`unknown`（不明） |
| `--volts` | 公称電圧（V）。三相は線間電圧です。 |
| `--pole` | `plus`、`minus`、`l`、`l1`、`l2`、`l3`、`n` |
| `--clear` | 指定を解除します。 |

```{testcase-links} TC-CLI-037
```

## verify

図面を検証します。

```bash
madake verify
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 既定は全シートです。 |
| 出力 | 指摘がある場合は「検証結果: エラー N / 警告 N / 情報 N」と一覧。最後の行に電気検証の状態を表示します。 |
| `--json` | `diagnostics`（指摘）、`solve`（計算の状態）、`assumptions`（計算の前提）を持つJSONオブジェクトを出力します。 |
| 終了コード | 問題が見つかっても0です。実行できない場合は1です。 |

エラー、警告、未評価の項目がない場合は、「問題は見つかりませんでした。」と表示します。回路計算に失敗した場合と、ngspiceが見つからない場合は、表示しません。

未評価の項目がある場合は、「未評価の項目が N 件あります。」と表示します。未評価の項目は、一覧と「検証結果」の件数では警告か情報に含まれます。未評価になるコードは{doc}`/reference/verification-messages`を参照してください。

| 最後の行 | 状態 |
|---|---|
| 「電気検証: 計算済み」 | 回路計算の結果で判定しました。 |
| 「電気検証: 計算できませんでした (近似計算で判定)」 | 回路計算に失敗しました。 |
| 「電気検証: 近似計算 (ngspice が見つかりません)」 | 近似計算で判定しました。 |
| 「電気検証: 評価していません ({理由})」 | 電源がないなど、回路計算をしていません。 |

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
madake sim --operate PB1 --short P24
```

| 項目 | 内容 |
|---|---|
| `--sheet <ID>` | 結果を表示するシートです。既定はプロジェクト全体です。計算は常に全シートをまとめて行います。 |
| `--operate <REF,...>` | 操作した状態にする機器です。a接点は閉、b接点は開、c接点はa接点側です。既定はなしです。 |
| `--open <REF,...>` | 開路にするスイッチと接点です。既定はなしです。 |
| `--set <REF.ATTR=VALUE>` | 属性の置き換えです。繰り返し指定できます。既定はなしです。 |
| `--short <NET,...>` | 接地へ短絡させるネットの名前か線番です。繰り返し指定できます。既定はなしです。 |
| `--case <NAME\|ID>` | 計算ケースです。既定はなしです。 |
| 出力 | DC動作点、ネット電圧、部品電流、注意、定格超過、操作した機器、計算の前提 |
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
| `<KIND>` | `svg`、`pdf`、`dxf`、`kicad`、`pdf-book`、`bom`、`wire-list`（`from-to`）、`terminal-chart`、`terminal-diagram`、`xref-table`（`xref`）、`plc-io`（`plc`）、`panel-placement`（`panel`）、`cable-list`（`cables`）、`panel-wiring`、`load-table`、`protection-table`、`harness`、`mark-tubes`、`wire-cut`（必須） |
| `<PATH>` | 保存先です（必須）。 |
| `--sheet <ID>` | `svg`、`pdf`、`dxf`、`kicad` の対象です。既定は先頭のシートです。帳票では `--terminal` と併用して、端子台を探すシートを指定します。`pdf-book` では使いません。 |
| `--terminal <REF\|ID>` | `terminal-chart`、`terminal-diagram` の対象を1台に限定します。既定は全台です。 |
| `--format <csv\|pdf>` | 帳票の形式です。既定は拡張子が `.pdf` ならPDF、それ以外はCSVです。 |
| `--reports <KIND,...>` | `pdf-book` に付ける帳票です。`wire-list`、`terminal-chart`、`terminal-diagram`、`bom`、`xref`、`plc-io`、`panel-placement`、`cable-list`、`panel-wiring`、`load-table`、`protection-table`、`harness`、`mark-tubes`、`wire-cut` を指定できます。並べた順に付きます。既定は `load-table`、`protection-table`、`harness`、`mark-tubes`、`wire-cut` を除く9種です。帳票を付けない場合は `none` を指定します。 |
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
| `<PATH>` | 保存先の `.mdkproj` ファイルです（必須）。`.kicad_sch` と `.dxf` には保存できません。 |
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
| `--mode <append\|except-manual\|renumber>` | 既定は `append` です。`new` は `append`、`all` は `renumber` と同じです。 |
| `--start <START>` | 既定は1です。 |
| `--fixed <FIXED>...` | この実行で変更しない線番です。空白かカンマで区切ります。 |
| 出力 | 線番を書いた配線の本数。変更がない場合はその旨 |
| 終了コード | 0、1、2 |

## wire-numbering

線番の書式を表示、変更します。指定がない場合は表示だけです。元に戻すことができます。

```bash
madake wire-numbering
madake wire-numbering --preset per-connection
madake wire-numbering --scope net --through-terminal change
```

指定できる値は{doc}`/how-to/automation/cli-renumber`を参照してください。

## wire-numbers

線番の一覧（線番、状態、配線の本数）を表示します。接続ごとの番号は、接続の件数も表示します。

```bash
madake wire-numbers
```

| 項目 | 内容 |
|---|---|
| `--duplicates` | 同じ文字の線番が2つ以上あるものだけを表示します。 |
| 終了コード | 0、1、2 |

## wire-number-state

線番の状態を変更します。確定の線番は、採番で変わりません。

```bash
madake wire-number-state issued 100 101
```

| 項目 | 内容 |
|---|---|
| `<STATE>` | `auto`（自動）、`manual`（手動）、`issued`（確定）です（必須）。 |
| `<線番>...` | 対象の線番です。空白かカンマで区切ります。 |
| `--all` | すべての線番を対象にします。 |
| 出力 | 状態を変更した線番の件数 |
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
