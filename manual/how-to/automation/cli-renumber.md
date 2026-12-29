# madakeコマンドで線番を自動で振る

ネット単位で、線番を自動で振ります。

:::{admonition} 前提
:class: prereq
1. {doc}`/how-to/automation/cli` の手順で `madake` コマンドをインストールしていること。
2. MadakeCADを起動し、プロジェクトを開いていること。
:::

画面の例は、{download}`見本ファイル 01-push-button-lamp.mdkproj </samples/01-push-button-lamp.mdkproj>`を開いた状態です（{doc}`/tutorials/push-button-lamp`）。

:::{div} flow
- 方式を決める
- コマンドを実行
- 画面で線番を確認
:::

`--lang en` を指定すると、結果は英語で表示されます。

## 手順

```{image} /_images/automation-renumber-before.png
:alt: 線番が1、2、3の回路。
```

:::{div} steps
1. 線番がないネットにだけ番号を振ります。

   ```bash
   madake renumber
   ```

2. すべての番号を101から振り直す場合は、次のコマンドを実行します。

   ```bash
   madake renumber --mode renumber --start 101
   ```

3. 手で入力した線番を残して、自動で付けた線番だけを振り直す場合は、次のコマンドを実行します。

   ```bash
   madake renumber --mode except-manual
   ```

4. 変更したくない線番がある場合は、`--fixed` に線番を指定して振り直します。複数の線番は空白かカンマで区切ります。

   ```bash
   madake renumber --mode renumber --fixed 100 101
   ```

5. 画面で線番を確認します。
:::

```{image} /_images/automation-renumber-after.png
:alt: `madake renumber --mode renumber --start 101` の実行後。線番が101、102、103になっています。
```

:::{admonition} 結果
:class: result
線番を書いた配線の本数が表示されます。付いていた線番が変わった場合は「変更した既存の線番」の行に前後の線番が、`--sheet` で指定したシートのほかにも線番を書いた場合は「線番を書いたほかのシート」の行にシート名が表示されます。変更がない場合は、「線番の変更はありません (対象のネットは全て採番済みです)」と表示されます。
:::

:::{warning}
`--sheet` を省略すると、プロジェクト全体が対象です。`--mode renumber` は、確定の線番を除くすべての線番を振り直します。手で入力した線番も変わります。製作済みの盤の図面では、現物の線番と合わなくなる場合があります。取り消すには `madake undo` を実行します。
:::

## オプション

| オプション | 既定値 | 内容 |
|---|---|---|
| `--sheet <シートID>` | プロジェクト全体 | 対象のシートを指定します。 |
| `--mode append`（`new` も可） | この値が既定 | 線番がない配線にだけ番号を振ります。手動と確定の線番は変更しません。自動で付けた線番は、1つのネットに2つ以上ある場合と、2つ以上のネットに分かれた場合だけ変わります。 |
| `--mode except-manual` | | 自動で付けた線番だけを振り直します。手動と確定の線番は変更しません。 |
| `--mode renumber`（`all` も可） | | 自動と手動の線番を振り直します。確定の線番は変更しません。 |
| `--start <番号>` | 書式の開始番号 | 最初の番号を指定します。 |
| `--fixed <線番>...` | なし | この実行で変更しない線番を指定します。指定した線番は、ほかのネットにも付けません。 |

番号は、シートの順に、上から下、同じ高さでは左から右の順に振ります。

同じ名前のネットラベル（`EMG` など）で2枚以上のシートにつながるネットには、プロジェクト全体で1つの番号を振ります。`--sheet` を指定しても、そのネットはほかのシートの配線にも同じ番号が付きます。信号の名前のネットラベルが付いたネットにも、ほかのネットと同じように番号を振ります。

電源と接地の名前（`P24`、`N24`、`PE` など）を持つネットには、どの方式でも番号を振りません。名前の一覧は{doc}`/how-to/wiring/wire-numbers`を参照してください。

## 線番の状態を変更する

線番には、自動・手動・確定の3つの状態があります。採番で付けた線番は自動、画面で入力した線番は手動です。確定の線番は、どの方式でも変わりません。

:::{div} steps
1. 線番の一覧を表示します。

   ```bash
   madake wire-numbers
   ```

2. 状態を変更します。次の例は、線番 100 と 101 を確定にします。

   ```bash
   madake wire-number-state issued 100 101
   ```

3. すべての線番を確定する場合は、次のコマンドを実行します。

   ```bash
   madake wire-number-state issued --all
   ```
:::

`madake wire-number-state auto` で自動に変更した線番は、`--mode except-manual` で振り直せます。取り消すには `madake undo` を実行します。

線番の文字の形、増分、除外する番号は、アプリで保存した線番の書式に従います。書式は{doc}`/how-to/wiring/wire-numbers`を参照してください。

## 線番を確定する

配線に確定の設定を付けると、その線番は自動採番で変わりません。確定の設定は線番に付くため、同じネットの配線にも反映されます。設定はプロジェクトのファイルに保存されます。画面の［線番］と、MCPの採番でも同じです。確定した線番は、ほかのネットには付けません。確定した線番と同じ番号が、確定していない別のネットに付いている場合は、`--mode renumber` で、そのネットに新しい番号が付きます。プロジェクト全体を対象にした場合は、別のシートのネットも同じです。`--mode append` は、すでに付いている線番を変更しません。

確定は、`madake wire-number-state issued`、または次の編集コマンドで付けます。画面で確定する方法は{doc}`/how-to/wiring/wire-numbers`を参照してください。

:::{div} steps
1. シートIDを確認します。

   ```bash
   madake project
   ```

2. 確定するネットの配線のIDを確認します。結果の `wire_ids` が配線のID、`wire_no` が線番です。

   ```bash
   madake netlist --sheet 手順1で確認したシートID --json
   ```

3. `fix-wire-number.json` を作成します。`numbers` には、ネットの配線をすべて指定します。`number` には、今の線番を指定します。

   ```json
   [
     {
       "type": "set_wire_numbers",
       "sheet_id": "手順1で確認したシートID",
       "numbers": [
         { "wire_id": "手順2で確認した配線のID", "number": "100", "fixed": true }
       ]
     }
   ]
   ```

4. ファイルを実行します。

   ```bash
   madake exec fix-wire-number.json
   ```
:::

確定を解除する場合は、`"fixed": false` を指定して実行します。ネットの中に確定した配線が1本でも残っていると、そのネットの線番は確定されたままです。

| 条件 | 動作 |
|---|---|
| `fixed` を省略した | 確定の設定は変わりません。 |
| `number` に `null` を指定した | 線番が削除され、確定も解除されます。 |
| 線番がない配線に `"fixed": true` を指定した | エラーになり、図面は変わりません。 |
| 確定したシートを複製した | 複製したシートには、線番も確定の設定もありません。 |

## 線番の単位と書式の型を変更する

次の設定は、画面の［線番の書式］に入力欄がありません。`madake wire-numbering` で変更します。書式を変更しても、付いている線番は変わりません。次の採番から使用します。

:::{div} steps
1. 今の書式を表示します。

   ```bash
   madake wire-numbering
   ```

2. 電線1本ごとに番号を付ける場合は、次のコマンドを実行します。

   ```bash
   madake wire-numbering --preset per-connection
   madake renumber
   ```

3. 電位名と連番（`CTRL-1` など）にする場合は、次のコマンドを実行します。

   ```bash
   madake wire-numbering --preset by-potential
   ```

4. 端子台の端子の両側を別の番号にする場合は、次のコマンドを実行します。

   ```bash
   madake wire-numbering --through-terminal change
   ```
:::

| 指定 | 動作 |
|---|---|
| `--preset sequential` | 連番です。 |
| `--preset sheet-line` | シート番号、行、連番です。連番はシートごとに戻ります。 |
| `--preset by-potential` | 電位名、`-`、連番です。連番は電位名ごとに戻ります。 |
| `--preset per-connection` | 接続（電線1本）ごとに番号を付けます。 |
| `--scope net` / `--scope connection` | 番号を付ける単位を指定します。 |
| `--through-terminal keep` / `change` | 端子台の端子で番号を変えるかを指定します。ネットごとの番号の場合に働きます。 |

電位名は、電位を指定したネットラベルか電源の印の名前です。電位の指定は、`madake potential-set` で行います。電位名がないネットの番号は、電位名と区切りの文字を省きます。

`P24` や `N24` などの電源と接地の名前を持つネットには、電位名の書式でも番号を振りません。

接続ごとの番号では、分岐したネットの電線それぞれに番号が付きます。番号の異なる電線が通る配線は番号を持たず、図面と帳票には接続の番号が表示されます。ケーブルの芯だけの接続と、ほかの電線と同じ配線だけを通る接続の番号は、帳票にだけ表示されます。KiCadへの書き出しには、接続ごとの番号を出力しません。

配線や接続順の変更で接続先の端子が変わった電線には、線番がなくなります。変更した後に `madake renumber` を実行してください。線番がない電線に、新しい番号が付きます。

ネットごとの番号に戻す場合は、`madake wire-numbering --scope net` の後に `madake renumber` を実行します。採番するまでは、接続ごとの番号が残ります。採番すると、1つのネットの番号が1つになります。確定の線番がある場合は、その番号が残ります。

## テストケース

```{testcase-links} TC-CLI-019 TC-CLI-020 TC-CLI-024 TC-CLI-028 TC-CLI-029 TC-CLI-036 TC-CLI-038 TC-CLI-039 TC-CLI-040
```
