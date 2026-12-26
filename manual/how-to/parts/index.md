# 部品DB

型番と定格を持つ部品の一覧です。部品を選択して、型番が設定されたシンボルを配置できます。

部品DBは、プロジェクトとは別のファイルです。どのプロジェクトからも同じ部品DBを使います。

```{toctree}
:maxdepth: 1

place
contact-terminals
part-number
wire-parts
search
register
model-3d
```

## 部品DBのファイル

::::{tab-set}
:sync-group: platform

:::{tab-item} macOS
:sync: macos
`~/Library/Application Support/MadakeCAD/parts.sqlite`
:::

:::{tab-item} Windows
:sync: windows
`%APPDATA%\MadakeCAD\parts.sqlite`
:::

:::{tab-item} Linux
:sync: linux
`~/.local/share/MadakeCAD/parts.sqlite`
:::
::::

環境変数 `MADAKE_PARTS_DB` を指定すると、別のファイルを使えます。新しく作成した部品DBには、型番が `MDK-` で始まる架空の見本が登録されています。

:::{warning}
部品DBを開けないときは、一時ファイルの部品DBで起動します。一時ファイルに登録した部品は、失われる場合があります。部品DBのバックアップは、上のファイルをコピーして作成してください。以前のバージョンの部品DBを更新するときは、更新前の内容が同じフォルダに `parts.v7.sqlite.bak` のような名前で残ります。
:::

図面には、配置した時点の型番と定格が保存されます。部品DBをあとから変更しても、配置済みの部品は変わりません。
