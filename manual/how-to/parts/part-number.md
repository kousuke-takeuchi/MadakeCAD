# 配置済みの部品に型番を設定する

配置した部品の［型番/値］を入力します。

:::{admonition} 前提
:class: prereq
1. 図面に部品が配置されていること。
:::

:::{div} flow
- 部品を選択
- ［型番/値］を入力
- ［適用］
:::

## 手順

:::{admonition} 画面写真（準備中）
:class: shot-todo
`parts-number-properties`: 部品を選択した状態の［プロパティ］。手順2、3の位置に番号を付ける。
:::

:::{div} steps
1. 図面の部品を選択します。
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
