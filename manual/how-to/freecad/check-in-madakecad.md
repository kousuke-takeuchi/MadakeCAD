# MadakeCADで対応付けと実測の長さを確認する

FreeCADから書き込んだ対応付けと長さを、MadakeCADのプロパティで確認します。

:::{admonition} 前提
:class: prereq
1. FreeCADから、対応付けまたは長さを書き込んでいること。
:::

:::{div} flow
- 部品または配線を選択
- プロパティを確認
- 保存
:::

## 手順

:::{admonition} 画面写真（準備中）
:class: shot-todo
`freecad-mad-part-link`: 部品のプロパティの［3D対応付け］。手順1、2の位置に番号を付ける。
:::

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

:::{admonition} 画面写真（準備中）
:class: shot-todo
`freecad-mad-wire-length`: 配線のプロパティの［長さ m］と［FreeCAD計測］。手順4の位置に番号を付ける。
:::

## 長さを手作業で変更する

［長さ m］の値を変更して［適用］をクリックすると、出所は手入力になります。
［FreeCAD計測］の表示はなくなり、ステータスバーに上書きの通知が表示されます。
FreeCADから書き戻すと、計測の値に戻ります。

長さは電線リストにも使われます。{doc}`/how-to/reports/index` を参照してください。

## テストケース

```{testcase-links} TC-FREECAD-011
```
