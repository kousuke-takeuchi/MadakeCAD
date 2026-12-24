# 端子台エディターから帳票を書き出す

表示している端子台のチャート（CSV）と端子接続図（PDF）を書き出します。

:::{admonition} 前提
:class: prereq
1. 端子台を配置したシートを表示していること。
2. 端子台エディターの開き方は{doc}`/how-to/terminals/open-editor`を参照してください。
:::

:::{div} flow
- 端子台エディター
- ［チャートを生成］または［端子接続図を生成］
- 保存先を指定
:::

## 手順

:::{admonition} 画面写真（準備中）
:class: shot-todo
`terminals-export-editor`: 端子台エディターの下部。手順2、3の位置に番号を付ける。
:::

:::{div} steps
1. 端子台エディターを開きます。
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
