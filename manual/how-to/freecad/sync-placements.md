# 部品の配置を書き戻す

FreeCADで配置した位置と向きを、MadakeCADに書き込みます。

:::{admonition} 前提
:class: prereq
1. {doc}`link-parts` の手順で、部品を対応付けていること。
2. 対応付けたオブジェクトがあるFreeCADのドキュメントを表示していること。
:::

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

:::{div} flow
- ［Parts］タブ
- ［Sync placements］
- MadakeCADで確認
:::

## 手順

```{image} /_images/freecad-placement-sync.png
:alt: ［Parts］タブで［Sync placements］をクリックし、［Placement］の列に配置が表示された状態。
```

:::{div} steps
1. ［Parts］タブをクリックします。
2. ［Sync placements］をクリックします。
:::

:::{admonition} 結果
:class: result
対応付けたオブジェクトの基点（mm）とZ軸まわりの回転角度がMadakeCADに記録されます。
［Placement］の列に「(120, 45.5, 0) mm / 90°」のように表示されます。
:::

Z軸以外の軸で傾けたオブジェクトは、回転角度を0°として記録します。
対象のオブジェクト名は状態の行に表示されます。
書き戻しは、MadakeCADの［元に戻す］の1回で元に戻ります。

## テストケース

```{testcase-links} TC-FREECAD-010
```
