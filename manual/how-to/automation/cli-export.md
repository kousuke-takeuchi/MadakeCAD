# madakeコマンドで図面と帳票を書き出す

開いているプロジェクトの図面と帳票を、コマンドでファイルに書き出します。

:::{admonition} 前提
:class: prereq
1. {doc}`/how-to/automation/cli` の手順で `madake` コマンドをインストールしていること。
2. MadakeCADを起動し、プロジェクトを開いていること。
:::

:::{div} flow
- 種類を決める
- 保存先を指定して実行
- ファイルを確認
:::

## 手順

:::{div} steps
1. 先頭のシートをPDFに書き出します。

   ```bash
   madake export pdf ~/madakecad-demo/sheet.pdf
   ```

2. 表紙、全シート、部品表と電線リストを1つのPDFに書き出します。`--reports` を省くと、負荷・電圧降下一覧、保護機器一覧、ハーネス表、マークチューブデータ、電線切断リストを除く9種の帳票が付きます。`--reports none` を指定すると、帳票は付きません。

   ```bash
   madake export pdf-book ~/madakecad-demo/book.pdf --reports wire-list,bom
   ```

3. 端子台X1の端子接続図を書き出します。

   ```bash
   madake export terminal-diagram ~/madakecad-demo/x1.pdf --terminal X1
   ```
:::

:::{admonition} 結果
:class: result
指定した場所にファイルが作成され、書き出し先が表示されます。帳票は、CSVなら行数、PDFならページ数も表示されます。
:::

:::{warning}
同じ名前のファイルは、確認せずに上書きします。相対パスは、コマンドを実行したフォルダから解釈します。
:::

## 書き出せる種類

| 種類 | 内容 | 対象 |
|---|---|---|
| `svg` | SVG形式の図面 | 1シート |
| `pdf` | PDF形式の図面 | 1シート |
| `dxf` | DXF形式の図面（AutoCAD 2000形式） | 1シート |
| `kicad` | KiCadの回路図（`.kicad_sch`） | 1シート |
| `pdf-book` | 表紙、全回路図シート、帳票をまとめたPDF | プロジェクト全体 |
| `bom` | 部品表 | プロジェクト全体 |
| `wire-list`（別名 `from-to`） | From-To電線リスト | プロジェクト全体 |
| `terminal-chart` | 端子台チャート | プロジェクト全体、または端子台1台 |
| `terminal-diagram` | 端子接続図（PDFのみ） | プロジェクト全体、または端子台1台 |
| `xref-table`（別名 `xref`） | クロスリファレンス表 | プロジェクト全体 |
| `plc-io`（別名 `plc`） | PLC I/Oレポート | プロジェクト全体 |
| `panel-placement`（別名 `panel`） | 盤内部品配置表 | プロジェクト全体 |
| `cable-list`（別名 `cables`） | ケーブル一覧 | プロジェクト全体 |
| `panel-wiring` | 盤内配線図 | プロジェクト全体 |
| `load-table` | 負荷・電圧降下一覧 | プロジェクト全体 |
| `protection-table` | 保護機器一覧 | プロジェクト全体 |

帳票の形式は、拡張子が `.pdf` ならPDF、それ以外はCSVです。`--format csv` または `--format pdf` でも指定できます。

`--sheet <シートID>` は、`svg`、`pdf`、`dxf`、`kicad` の対象シートを指定します。省略すると先頭のシートです。

## テストケース

```{testcase-links} TC-CLI-010 TC-CLI-011 TC-CLI-012 TC-CLI-025
```
