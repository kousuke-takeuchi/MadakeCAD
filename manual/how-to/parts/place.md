# 部品DBから部品を配置する

型番と定格が設定されたシンボルを図面に配置します。

:::{admonition} 前提
:class: prereq
1. 回路図のシートを開いていること。
:::

画面の例は、{download}`見本ファイル 02-self-holding-relay.mdkproj </samples/02-self-holding-relay.mdkproj>`を開いた状態です（{doc}`/tutorials/self-holding`）。

:::{div} flow
- ［部品挿入］
- 部品を検索
- 部品を選択
- 図面をクリック
:::

## 手順

```{image} /_images/parts-place-ribbon.png
:alt: ［回路図］タブの左端にある［部品挿入］。
```

```{image} /_images/parts-place-dialog.png
:alt: 検索欄に「MDK-RLY-24V」と入力し、部品DBの一覧に1件表示された状態。
```

:::{div} steps
1. ［回路図］タブをクリックします。
2. ［部品挿入］をクリックします。
3. ［検索 (名称・記号)］の欄に、型番、名称、メーカーの一部を入力します。
4. ［部品DB (グローバルマスタ)］の一覧から部品を選択します。
5. 図面の配置する位置をクリックします。
6. `Esc` キーで配置を終了します。
:::

:::{admonition} 結果
:class: result
シンボルが配置されます。参照記号が自動で付き、［型番/値］に型番が設定されます。
:::

配置する前に `R` キーで回転できます。配置後は、シンボルを選択して `R` キーで回転、`X` キーと `Y` キーで反転できます。

## 設定される値

| 部品DBの項目 | 図面での設定先 |
|---|---|
| 型番 | ［型番/値］ |
| 定格電圧、定格電流 | 「電気特性」の「部品DB」の値（{doc}`/how-to/simulation/electrical`）。検証とシミュレーションで使います。 |
| 接点構成（リレーなど） | 属性 `contact_config`。接点数の確認と端子番号に使います（{doc}`/how-to/parts/contact-terminals`）。 |
| 端子の定義（リレーなど） | 属性 `function_template`。端子番号に使います。 |

一致する部品がないときは、部品DBの一覧は表示されません。部品のシンボルが設定されていないときは、ステータスバーに「部品 {型番}: 既定シンボルが未設定または不明です」と表示され、配置できません。

## テストケース

```{testcase-links} TC-PARTS-001 TC-PARTS-002
```
