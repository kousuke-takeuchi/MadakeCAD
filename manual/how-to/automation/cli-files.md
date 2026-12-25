# madakeコマンドでプロジェクトを保存して開く

起動中のアプリのプロジェクトを、ターミナルから保存したり開いたりします。

:::{admonition} 前提
:class: prereq
1. {doc}`/how-to/automation/cli` の手順で `madake` コマンドをインストールしていること。
2. MadakeCADを起動していること。
:::

:::{div} flow
- 開いている内容を保存
- 別のファイルを開く
- 内容を確認
:::

## 手順

:::{div} steps
1. 開いているプロジェクトを保存します。

   ```bash
   madake save ~/madakecad-demo/backup.mdkproj
   ```

2. 別のプロジェクトを開きます。

   ```bash
   madake open ~/madakecad-demo/demo-conveyor.mdkproj
   ```

3. 開いた内容を確認します。

   ```bash
   madake status
   ```
:::

:::{admonition} 結果
:class: result
`保存しました:` と `読み込みました:` に続けて、ファイルの場所が表示されます。アプリの画面には、開いたプロジェクトが表示されます。
:::

:::{warning}
`madake open` は、保存していない変更を確認せずに置き換えます。置き換えは元に戻せません。先に `madake save` を実行してください。
:::

:::{warning}
`madake open` を実行しても、アプリの画面が覚えている保存先は変わりません。画面で上書き保存すると、前に開いていたファイルが新しい内容で置き換わる場合があります。`madake open` の後は、アプリを再起動してから画面で編集するか、`madake save` で保存してください。
:::

:::{warning}
同じ名前のファイルがある場合、`madake save` は確認せずに上書きします。相対パスは、コマンドを実行したフォルダから解釈します。
:::

## 開けるファイル

| 拡張子 | 動作 |
|---|---|
| `.mdkproj` | プロジェクトを開きます。 |
| `.kicad_sch` | KiCadの回路図を読み込みます。 |
| `.dxf` | DXFの図面を読み込みます。 |

KiCadとDXFを読み込むと、シンボル、配線などの件数と、読み込めなかった内容が表示されます。

DXFで配線とみなすレイヤーは、`--wire-layer` で指定します。省略すると、名前に `WIRE` を含むレイヤーが対象です。このオプションは、DXF以外では使えません。

```bash
madake open ~/madakecad-demo/demo-import.dxf --wire-layer WIRES
```

## テストケース

```{testcase-links} TC-CLI-008 TC-CLI-009 TC-CLI-024
```
