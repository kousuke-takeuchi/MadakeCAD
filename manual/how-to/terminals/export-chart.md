# 端子台エディタから帳票を書き出す

表示している端子台のチャート（CSV）と端子接続図（PDF）を書き出します。

:::{admonition} 前提
:class: prereq
1. 端子台を配置したシートを表示していること。
2. 端子台エディタの開き方は{doc}`/how-to/terminals/open-editor`を参照してください。
:::

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

:::{div} flow
- 端子台エディタ
- ［チャートを生成］または［端子接続図を生成］
- 保存先を指定
:::

## 手順

```{image} /_images/terminals-export-editor.png
:alt: 端子台エディタの下部。［チャートを生成］と［端子接続図を生成］の位置。
```

:::{div} steps
1. 端子台エディタを開きます。
2. チャートを書き出す場合は、［チャートを生成］をクリックして保存先を指定します。
3. 端子接続図を書き出す場合は、［端子接続図を生成］をクリックして保存先を指定します。
:::

:::{admonition} 結果
:class: result
指定した場所にファイルが作成され、画面下部のステータスバーに行数またはページ数と保存先が表示されます。
:::

出力形式の選択と、全端子台をまとめた出力は、{doc}`/how-to/reports/terminal-chart`と{doc}`/how-to/reports/terminal-diagram`を参照してください。

## テストケース

```{testcase-links} TC-TERM-017
```
