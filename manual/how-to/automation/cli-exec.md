# 編集コマンドをまとめて実行する

JSONファイルに書いた編集コマンドを順に実行します。元に戻す操作とやり直しも、コマンドで実行できます。

:::{admonition} 前提
:class: prereq
1. {doc}`/how-to/automation/cli` の手順で `madake` コマンドをインストールしていること。
2. MadakeCADを起動し、プロジェクトを開いていること。
:::

画面の例は、{download}`見本ファイル 02-self-holding-relay.mdkproj </samples/02-self-holding-relay.mdkproj>`を開いた状態です（{doc}`/tutorials/self-holding`）。

:::{div} flow
- シートIDを確認
- JSONファイルを作成
- 実行
- 必要なら元に戻す
:::

`--lang en` を指定すると、結果は英語で表示されます。

## 手順

:::{div} steps
1. 編集するシートのIDを確認します。

   ```bash
   madake project
   ```

2. `demo-commands.json` を作成します。`sheet_id` には手順1のIDを指定します。`id` には、ほかで使っていないUUID（重複しない形式のID）を指定します。

   ```json
   [
     {
       "type": "add_entity",
       "sheet_id": "手順1で確認したシートID",
       "entity": {
         "kind": "symbol",
         "id": "11111111-2222-4333-8444-555555555555",
         "symbol_id": "battery",
         "at": { "x": 50, "y": 50 },
         "reference": "BT2",
         "value": "24 V"
       }
     }
   ]
   ```

3. ファイルを実行します。

   ```bash
   madake exec ~/madakecad-demo/demo-commands.json
   ```

4. 実行した編集を取り消します。

   ```bash
   madake undo
   ```

5. 取り消した編集をやり直します。

   ```bash
   madake redo
   ```
:::

```{image} /_images/automation-exec-after.png
:alt: ファイルを実行したあとの図面。左上に直流電源BT2が追加されています。
```

:::{admonition} 結果
:class: result
手順3では、実行した件数と変更した件数が表示され、アプリの図面に直流電源が追加されます。手順4、5では、「元に戻しました」「やり直しました」と表示されます。
:::

:::{warning}
途中のコマンドが失敗すると、それより前のコマンドは適用されたまま残ります。エラーの `applied` が適用した件数です。その回数だけ `madake undo` を実行すると、実行前の図面に戻ります。
:::

## ファイルの形式

ファイルの内容は、コマンドの配列（`[` と `]` で囲んだ一覧）です。`type` でコマンドの種類を指定します。座標の単位はmmで、用紙の左上が原点です。

| `type` | 内容 |
|---|---|
| `add_sheet` | シートを追加します。`name`、`size`（`A4` から `A0`）、`orientation`（`Landscape` または `Portrait`）を指定します。`id`（UUID）を指定すると、同じファイルの後のコマンドで、そのシートを `sheet_id` に指定できます。省略すると自動で決まります。使用中の `id` と、空の名前、ほかのシートと同じ名前は指定できません。 |
| `rename_sheet` | シート名を変更します。空の名前と、ほかのシートと同じ名前は指定できません。 |
| `remove_sheet` | シートを削除します。最後の1枚は削除できません。 |
| `add_entity` | 図面の要素（シンボル、配線など）を追加します。 |
| `update_entity` | 要素を変更します。 |
| `move_entities` | 要素を移動します。配線は追従しません。 |
| `transform_entities` | 要素を移動、回転、反転します。部品に接続している配線は追従します（{doc}`/how-to/automation/cli-transform`）。 |
| `delete_entities` | 要素を削除します。 |
| `set_project_meta` | プロジェクト名、番号、表題欄の共通項目を設定します。 |
| `renumber_wires` | 線番を自動で振ります。 |

すべての種類と項目は、MCPの `execute_commands` ツールの入力の定義で確認できます（{doc}`/how-to/automation/mcp`）。

コマンドは、1件ごとに1回の編集になります。画面の元に戻す操作でも、1件ずつ取り消します。

## テストケース

```{testcase-links} TC-CLI-021 TC-CLI-022 TC-CLI-023 TC-CLI-033
```
