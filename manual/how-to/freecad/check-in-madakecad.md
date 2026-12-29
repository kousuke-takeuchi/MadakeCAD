# MadakeCADで対応付けと実測の長さを確認する

FreeCADから書き込んだ対応付けと長さを、MadakeCADのプロパティで確認します。

:::{admonition} 前提
:class: prereq
1. FreeCADから、対応付けまたは長さを書き込んでいること。
:::

画面の例は、{download}`見本ファイル 04-motor-starter.mdkproj </samples/04-motor-starter.mdkproj>`を開いた状態です（{doc}`/tutorials/motor-starter`）。3D対応付けと電線の長さは、撮影用に書き込んだ例です。見本ファイルには含まれていません。

:::{div} flow
- 部品または配線を選択
- プロパティを確認
- 保存
:::

## 手順

```{image} /_images/freecad-mad-part-link.png
:alt: 電動機M1を選択し、プロパティの［3D対応付け］にFreeCADのオブジェクト名と配置が表示された状態。
```

```{image} /_images/freecad-mad-wire-length.png
:alt: 長さを書き戻した配線を選択し、［長さ m］の横に［FreeCAD計測］が表示された状態。
```

:::{div} steps
1. 対応付けた部品をクリックして選択します。
2. プロパティの［3D対応付け］を確認します。
3. 長さを書き戻した配線をクリックして選択します。
4. プロパティの［長さ m］を確認します。
:::

:::{admonition} 結果
:class: result
部品には、FreeCADのオブジェクト名と、書き戻した配置が表示されます。
実測の長さには、［FreeCAD計測］が表示されます。
:::

［3D対応付け］にポインタを合わせると、FreeCADのファイルのパスが表示されます。

## 長さを手作業で変更する

［長さ m］の値を変更して［適用］をクリックすると、出所は手入力になります。
［FreeCAD計測］の表示はなくなり、ステータスバーに上書きの通知が表示されます。
FreeCADから書き戻すと、計測の値に戻ります。

長さは電線リストにも使われます。{doc}`/how-to/reports/index` を参照してください。

## テストケース

```{testcase-links} TC-FREECAD-011
```
