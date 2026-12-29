# シートをPDFに書き出す

表示しているシートを印刷用のPDFファイルに書き出します。

:::{admonition} 前提
:class: prereq
1. プロジェクトを開いていること。
2. 書き出すシートを表示していること。
:::

画面の例は、{download}`見本ファイル 03-control-power-supply.mdkproj </samples/03-control-power-supply.mdkproj>`を開いた状態です（{doc}`/tutorials/control-power`）。

:::{div} flow
- ［読み込み/書き出し］タブ
- ［PDF...］
- 保存先を指定
:::

## 手順

```{image} /_images/export-pdf-ribbon.png
:alt: ［読み込み/書き出し］タブのリボン。シートのタブ、［読み込み/書き出し］タブ、［PDF...］に番号を付けています。
```

:::{div} steps
1. 書き出すシートのタブをクリックして、表示します。
2. ［読み込み/書き出し］タブをクリックします。
3. ［PDF...］をクリックします。
4. 保存先とファイル名を指定して保存します。ファイル名の初期値は「シート名.pdf」です。
:::

:::{admonition} 結果
:class: result
指定した場所にPDFのファイルが作成され、画面下部のステータスバーに保存先が表示されます。書き出すのは、表示しているシート1枚だけです。
:::

## 書き出される内容

| 項目 | 内容 |
|---|---|
| 範囲 | 表示しているシート1枚 |
| 図枠 | 図枠と表題欄を含む |
| ページ | 1ページ。大きさはシートの用紙サイズと向き |
| 線と文字 | ベクター形式（拡大しても粗くならない） |

## コマンドラインで書き出す

`--sheet` を省略すると、1枚目のシートを書き出します。シートIDは `madake project` で確認できます。相対パスは、コマンドを実行したフォルダから解釈します。詳しくは{doc}`/how-to/automation/cli-export`を参照してください。

```bash
madake export pdf ~/madakecad-demo/sheet.pdf --sheet <シートID>
```

すべてのシートを1つのPDFにまとめる場合は、{doc}`/how-to/reports/pdf-book`を参照してください。

## テストケース

```{testcase-links} TC-EXPORT-002
```
