# 部品の配置を書き戻す

FreeCADで配置した位置と向きを、MadakeCADに書き込みます。

:::{admonition} 前提
:class: prereq
1. {doc}`link-parts` の手順で、部品を対応付けていること。
2. 対応付けたオブジェクトがあるFreeCADのドキュメントを表示していること。
:::

:::{div} flow
- ［Parts］タブ
- ［Sync placements］
- MadakeCADで確認
:::

## 手順

:::{admonition} 画面写真（準備中）
:class: shot-todo
`freecad-placement-sync`: ［Parts］タブの［Sync placements］。手順2の位置に番号を付ける。
:::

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
