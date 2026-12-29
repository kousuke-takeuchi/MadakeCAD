# FreeCADからMadakeCADに接続する

起動中のMadakeCADに接続して、プロジェクトのネット一覧を表示します。

:::{admonition} 前提
:class: prereq
1. {doc}`install-addon` の手順を終えていること。
2. 同じパソコンでMadakeCADを起動し、プロジェクトを開いていること。
:::

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

:::{div} flow
- ［MadakeCAD Link］を選択
- ［Port］を確認
- ［Connect］
- シートを選択
:::

## 手順

```{image} /_images/freecad-connect-panel.png
:alt: 接続後の［MadakeCAD Link］パネル。［Port］、［Connect］、［Sheet］の位置と、［Netlist］タブのネットの一覧。
```

:::{div} steps
1. FreeCADでワークベンチ［MadakeCAD Link］を選択します。
2. ［Port］が「9310」であることを確認します。
3. ［Connect］をクリックします。
4. ［Sheet］の一覧から、表示するシートを選択します。
:::

:::{admonition} 結果
:class: result
状態の行に、プロジェクト名、更新番号（rev）、シート数、部品数、配線数が表示されます。
［Netlist］タブに、選択したシートのネットが表示されます。
:::

## ［Netlist］タブの列

| 列 | 内容 |
|---|---|
| ［Net］ | ネット名 |
| ［Wire no.］ | 線番 |
| ［Label］ | ネットラベル |
| ［Pins］ | 接続しているピン（例: `K1:A1, TB1:3`） |
| ［Wires］ | 配線の本数 |

行を選択すると、そのネットに対応付けた部品と経路が、FreeCADの3Dビューで選択されます。

## 自動の更新

［Follow live］がオン（初期値）の場合、MadakeCADで図面を編集するとパネルが更新されます。
手動で読み直す場合は［Refresh］をクリックします。

## 接続できない場合

| 状態の行の表示 | 対処 |
|---|---|
| ［Not connected］ | ［Connect］をクリックします |
| 「MadakeCAD is not reachable on port 9310」で始まる文 | MadakeCADを起動してから、もう一度接続します |
| 「live follow ended」を含む文 | MadakeCADを起動して、［Connect］をクリックします |

MadakeCADのポートを環境変数`MADAKE_MCP_PORT`で変更している場合は、［Port］に同じ番号を入力します。
接続先は、このパソコン（`127.0.0.1`）だけです。

## テストケース

```{testcase-links} TC-FREECAD-002 TC-FREECAD-003
```
