# 盤内部品配置表を書き出す

盤レイアウトのシートに配置した部品の位置を一覧にして書き出します。

:::{admonition} 前提
:class: prereq
1. プロジェクトを開いていること。
2. 盤レイアウトのシートに部品を配置していること。配置は{doc}`/how-to/panel/index`を参照してください。
:::

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

:::{div} flow
- ［パネル］タブ
- ［配置表］
- 出力形式を選択
- 出力先を指定
- ［生成］
:::

## 手順

```{image} /_images/reports-panel-placement-ribbon.png
:alt: ［パネル］タブのリボン。［パネル］タブと［配置表］に番号を付けています。
```

```{image} /_images/reports-panel-placement-dialog.png
:alt: ［帳票の生成］の画面で［帳票:］が［盤内部品配置表］の状態。出力形式、［参照...］、［生成］に番号を付けています。
```

:::{div} steps
1. ［パネル］タブをクリックします。
2. ［配置表］をクリックします。［帳票の生成］の画面が開き、［帳票:］に［盤内部品配置表］が選択されます。
3. ［出力形式:］で［CSV］または［図面シート (PDF)］を選択します。
4. ［参照...］をクリックし、保存先とファイル名を指定します。
5. ［生成］をクリックします。
:::

:::{admonition} 結果
:class: result
指定した場所にファイルが作成されます。画面下部のステータスバーに、書き出した帳票名、件数（CSVは行数、PDFはページ数）、保存先が表示されます。
:::

## 出力例

次の出力例は、PLCモジュールの型番を架空の型番に置き換えて作成しています。

［図面シート (PDF)］で書き出したPDFの1ページ目です。

```{image} /_images/reports-panel-placement-output.png
:alt: 盤内部品配置表のPDFの1ページ目。
```

## 列の意味

| 列 | 内容 |
|---|---|
| アイテム番号 | バルーンの番号 |
| 参照記号 | 部品の参照記号 |
| 型番 | 部品の型番 |
| X | 部品の外形の左上の横位置（mm） |
| Y | 部品の外形の左上の縦位置（mm） |
| レール | 部品が載っているDINレール（例: レール1）。載っていない場合は空欄 |

整え案の比較で複製したシートの部品は、配置表に含めません。

## コマンドラインで書き出す

起動中のアプリに対して、次のコマンドでも書き出せます。相対パスは、コマンドを実行したフォルダから解釈します。詳しくは{doc}`/how-to/automation/cli-export`を参照してください。

```bash
madake export panel-placement ~/madakecad-demo/panel.csv
```

## テストケース

```{testcase-links} TC-REPORT-010
```
