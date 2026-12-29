# 電線品番の凡例を配置する

シートで使う電線の色、線径、品番、使用長の合計を表にして配置します。

:::{admonition} 前提
:class: prereq
1. プロジェクトを開いていること。
2. 回路図のシートを表示していること。
3. 配線を引いていること。
:::

画面の例は、{download}`見本ファイル 04-motor-starter.mdkproj </samples/04-motor-starter.mdkproj>`を開いた状態です（{doc}`/tutorials/motor-starter`）。

:::{div} flow
- ［電線品番凡例］
- 配置位置をクリック
:::

## 手順

```{image} /_images/wiring-legend.png
:alt: 図面に配置した電線品番の凡例の表。
```

:::{div} steps
1. ［回路図］タブをクリックします。
2. ［電線品番凡例］をクリックします。
3. 表を配置する位置をクリックします。
:::

:::{admonition} 結果
:class: result
凡例の表が配置されます。内容はシートの配線から自動で作成され、配線の変更に合わせて更新されます。
:::

表の位置は、{doc}`/how-to/editing/select-move-delete`の手順で移動します。表は回転、反転しても向きが変わりません。表だけを選択して `R`、`X`、`Y` キーを使った場合は、位置も変わりません。

:::{admonition} 改修中
:class: wip
この手順は改修中です。改修後に書き直します。現在の動作: 表の内容を直接編集することはできません。
:::

## テストケース

```{testcase-links} TC-WIRE-014 TC-WIRE-015 TC-WIRE-016
```
