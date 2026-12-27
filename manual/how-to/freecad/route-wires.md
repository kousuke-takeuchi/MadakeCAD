# 配線の経路を作成して対応付ける

FreeCADに配線の経路を作成し、図面の配線と対応付けます。

:::{admonition} 前提
:class: prereq
1. {doc}`link-parts` の手順で、配線の両端の部品を対応付けていること。
2. 両端の部品のオブジェクトを、別の位置に配置していること。
:::

:::{div} flow
- シートを選択
- ［Wires］タブ
- ［Create route stubs］
- 経路を編集
:::

## 経路の下書きを作成する

:::{admonition} 画面写真（準備中）
:class: shot-todo
`freecad-wires-stubs`: ［Wires］タブと作成された直線。手順1から3の位置に番号を付ける。
:::

:::{div} steps
1. ［Sheet］の一覧で、対象のシートを選択します。
2. ［Wires］タブをクリックします。
3. ［Create route stubs］をクリックします。
4. 作成された直線を、実際の経路の形に編集します。
:::

:::{admonition} 結果
:class: result
対応付けた部品どうしを結ぶ直線が「Route_線番」のような名前で、接続（端子から端子までの電線1本）ごとに作成されます。
:::

下書きは、プロジェクトのすべての接続が対象です。接続の一覧に対応していない以前のMadakeCADに接続した場合は、選択中のシートの配線ごとに作成します。
すでに経路がある接続は、作成しません。
両端の部品が同じ位置にある接続は作成されず、状態の行に表示されます。
直線を別のDraft Wireに置き換える場合は、次の手順で対応付けます。

## 自分で描いた経路を対応付ける

:::{div} steps
1. ［Wires］タブで配線の行を選択します。
2. 3Dビューで、経路のオブジェクト（Draft Wireなど）を選択します。
3. ［Link selected route］をクリックします。
:::

:::{admonition} 結果
:class: result
［Route object］の列にオブジェクト名が表示されます。
:::

| 列 | 内容 |
|---|---|
| ［Sheet］ | シート名 |
| ［Net］ | 線番。未採番の場合は空欄です |
| ［Length m］ | 現在の長さ（m） |
| ［Source］ | `manual`は手入力、`freecad`はFreeCADの計測です |
| ［Route object］ | 対応付けた経路のオブジェクト名 |

## テストケース

```{testcase-links} TC-FREECAD-007
```
