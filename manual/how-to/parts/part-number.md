# 配置済みの部品に型番を設定する

配置した部品の［型番/値］を入力します。

:::{admonition} 前提
:class: prereq
1. 図面に部品が配置されていること。
:::

画面の例は、{download}`見本ファイル 02-self-holding-relay.mdkproj </samples/02-self-holding-relay.mdkproj>`を開いた状態です（{doc}`/tutorials/self-holding`）。

:::{div} flow
- 部品を選択
- ［型番/値］を入力
- ［適用］
:::

## 手順

```{image} /_images/parts-number-properties.png
:alt: ランプ L1 を選択し、［プロパティ］の［型番/値］を表示した画面。
```

:::{div} steps
1. 図面の部品（例では L1）を選択します。
2. ［プロパティ］の［型番/値］に型番を入力します。
3. ［適用］をクリックします。
:::

:::{admonition} 結果
:class: result
部品の型番が変更されます。
:::

:::{warning}
この操作は文字だけを変更します。部品DBの定格電流と接点構成は設定されません。定格電流が必要な部品は、{doc}`/how-to/parts/place`の手順で配置し直してください。
:::

端子台の型番は、端子台の画面の［部品割当］で部品DBから割り当てられます（{doc}`/how-to/terminals/index`）。

## テストケース

```{testcase-links} TC-PARTS-003
```
