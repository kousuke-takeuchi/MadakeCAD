# 寸法線を配置する

盤の2点の距離を示す寸法線を配置します。

:::{admonition} 前提
:class: prereq
1. 盤レイアウトシートを表示していること。
:::

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

:::{div} flow
- ［寸法］
- 1点目をクリック
- 2点目をクリック
:::

## 手順

```{image} /_images/panel-dimension.png
:alt: 盤の外形の左右の角を2点としてクリックし、上側に400の寸法線を配置した盤面。
```

:::{div} steps
1. ［パネル］タブの［寸法］をクリックします。
2. 1点目をクリックします。部品の上をクリックすると、部品の中心が端点になります。
3. 2点目をクリックします。
4. `Esc` キーで作図を終了します。
:::

:::{admonition} 結果
:class: result
水平方向と垂直方向のうち距離が大きい方向の寸法線が、端点の10 mm外側（水平は上、垂直は左）に配置されます。部品を端点にした寸法線は、部品を移動すると値が変わります。
:::

値はmmで、直接は変更できません。

## テストケース

```{testcase-links} TC-PANEL-011
```
