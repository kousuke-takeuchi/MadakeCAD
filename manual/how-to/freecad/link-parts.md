# 部品をFreeCADのオブジェクトに対応付ける

図面の部品と、FreeCADの3Dのオブジェクトを対応付けます。

:::{admonition} 前提
:class: prereq
1. {doc}`connect` の手順で接続していること。
2. 3Dモデルを挿入する場合は、部品DBに3Dモデルのパスを登録していること。
3. 部品の［型番/値］が、部品DBの型番と一致していること。
:::

:::{div} flow
- ［Parts］タブ
- 部品の行を選択
- 挿入または対応付け
- MadakeCADで保存
:::

［Parts］タブは、部品（デバイス）ごとに1行を表示します。リレーのコイルと接点は1行です。対応付けもデバイスごとに1つです。

## 3Dモデルを挿入する

:::{admonition} 画面写真（準備中）
:class: shot-todo
`freecad-parts-insert`: ［Parts］タブ。手順1から3の位置に番号を付ける。
:::

:::{div} steps
1. ［Parts］タブをクリックします。
2. 部品の行を選択します。
3. ［Insert 3D model］をクリックします。
:::

:::{admonition} 結果
:class: result
開いているFreeCADのドキュメントに3Dモデルが追加され、部品に対応付けられます。
ドキュメントがない場合は、新しいドキュメントが作成されます。
:::

## 配置済みのオブジェクトを対応付ける

:::{admonition} 画面写真（準備中）
:class: shot-todo
`freecad-parts-link`: ［Parts］タブと3Dビューの選択。手順1から3の位置に番号を付ける。
:::

:::{div} steps
1. ［Parts］タブで部品の行を選択します。
2. 3Dビューで、対応するオブジェクトを選択します。
3. ［Link selected object］をクリックします。
:::

:::{admonition} 結果
:class: result
［FreeCAD object］の列にオブジェクト名が表示されます。
オブジェクトには、プロパティ`madake_id`が追加されます。
:::

対応付けを解除するには、行を選択して［Unlink］をクリックします。

:::{admonition} 結果
:class: result
［FreeCAD object］の列が空になります。
FreeCADで開いているドキュメントのうち、その部品の`madake_id`を持つオブジェクトから、`madake_id`プロパティが削除されます。
:::

MadakeCADの［元に戻す］で解除を取り消すと、MadakeCADの対応付けは元に戻ります。
FreeCADのオブジェクトの`madake_id`は元に戻りません。もう一度［Link selected object］で対応付けます。

## 列の内容

| 列 | 内容 |
|---|---|
| ［Sheet］ | シート名（リレーはコイルのシート） |
| ［Ref］ | 参照記号 |
| ［Part no.］ | 図面の［型番/値］ |
| ［3D model］ | 部品DBの3Dモデルのパス |
| ［FreeCAD object］ | 対応付けたオブジェクト名 |
| ［Placement］ | 書き戻した配置 |

## 3Dモデルのパスを登録する

挿入できる形式はSTEP、IGES、BREP、FCStdです。
MadakeCADの［プロパティ］の［3Dモデル］の行で登録します。手順は {doc}`/how-to/parts/model-3d` を参照してください。
登録したパスは、［MadakeCAD Link］パネルで［Refresh］をクリックすると反映されます。

対応付けはMadakeCADのプロジェクトに記録されます。
MadakeCADでプロジェクトを保存してください。

## テストケース

```{testcase-links} TC-FREECAD-004 TC-FREECAD-005 TC-FREECAD-006 TC-FREECAD-013
```
