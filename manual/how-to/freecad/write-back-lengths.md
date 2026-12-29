# 実測した電線の長さを書き戻す

FreeCADの経路の長さを測定して、MadakeCADの配線の長さに書き込みます。

:::{admonition} 前提
:class: prereq
1. {doc}`route-wires` の手順で、経路を配線に対応付けていること。
2. 経路のオブジェクトがあるFreeCADのドキュメントを表示していること。
:::

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

:::{div} flow
- ［Wires］タブ
- ［Measure routes → write back lengths］
- ［はい］
- MadakeCADで確認
:::

## 手順

```{image} /_images/freecad-writeback-confirm.png
:alt: ［Measure routes → write back lengths］をクリックして表示された確認の画面。
```

:::{div} steps
1. ［Wires］タブをクリックします。
2. ［Measure routes → write back lengths］をクリックします。
3. 確認の画面で［はい］をクリックします。FreeCADの表示言語が英語の場合は［Yes］です。
:::

:::{admonition} 結果
:class: result
長さがm単位（1mm刻み）でMadakeCADに書き込まれ、出所がFreeCADになります。
電線リストと、検証の電圧降下の計算に使われます。
:::

:::{warning}
手作業で入力した長さは、計測した値に置き換わります。接続ごとに作成した経路の長さは接続に記録され、From-To電線リストに出力されます。
MadakeCADの［元に戻す］を1回操作すると、書き戻し全体が元に戻ります。
:::

測定の対象は、表示中のFreeCADのドキュメントにある、`madake_id`が配線を指すオブジェクトと、`madake_connection`で接続を指すオブジェクトすべてです。
接続がMadakeCADにない経路の長さは、書き込まれません。経路の名前は、パネルに表示されます。操作の結果は、次の操作をするまでパネルに表示されます。
［Wires］タブで［Unlink］した経路は、`madake_id`と`madake_connection`のプロパティが削除されるため、測定の対象から外れます。
［Unlink］したときに閉じていたFreeCADのドキュメントの経路には、`madake_id`が残ります。対象から外す場合は、そのオブジェクトを削除するか、`madake_id`プロパティを空にします。

## テストケース

```{testcase-links} TC-FREECAD-008 TC-FREECAD-009 TC-FREECAD-012
```
