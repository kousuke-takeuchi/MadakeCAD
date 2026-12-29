# FreeCADにアドオンをインストールする

FreeCADにワークベンチ「MadakeCAD Link」を追加します。

:::{admonition} 前提
:class: prereq
1. FreeCAD 1.0以降をインストールしていること。
2. MadakeCADのソースコードの`freecad-addon`フォルダを用意していること。
:::

:::{div} flow
- FreeCADを終了
- `Mod`フォルダへコピー
- FreeCADを起動
- ワークベンチを選択
:::

## 手順

:::{div} steps
1. FreeCADを終了します。
2. FreeCADの`Mod`フォルダを開きます。
3. `freecad-addon`フォルダを、`MadakeCADLink`という名前でコピーします。
4. FreeCADを起動します。
5. ワークベンチの一覧から［MadakeCAD Link］を選択します。
:::

```{image} /_images/freecad-install-workbench.png
:alt: FreeCADのワークベンチの一覧で［MadakeCAD Link］を選ぶところと、画面右側の［MadakeCAD Link］パネル。
```

:::{admonition} 結果
:class: result
［MadakeCAD Link］のパネルが画面右側に表示されます。
ツールバーとメニューに［MadakeCAD Link panel］と［Refresh from MadakeCAD］が追加されます。
:::

## `Mod`フォルダの場所

::::{tab-set}
:sync-group: platform

:::{tab-item} macOS
:sync: macos
`~/Library/Application Support/FreeCAD/Mod/`
:::

:::{tab-item} Windows
:sync: windows
`%APPDATA%\FreeCAD\Mod\`
:::

:::{tab-item} Linux
:sync: linux
`~/.local/share/FreeCAD/Mod/`（または`~/.FreeCAD/Mod/`）
:::
::::

コピーの代わりに、シンボリックリンクを作成することもできます。

## テストケース

```{testcase-links} TC-FREECAD-001
```
