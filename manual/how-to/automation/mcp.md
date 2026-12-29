# MCPクライアントを接続する

AIアプリなどのMCPクライアント（MCPで接続する側のプログラム）から、起動中のMadakeCADを操作します。

:::{admonition} 前提
:class: prereq
1. MadakeCADを起動し、プロジェクトを開いていること。
2. Streamable HTTP（MCPの通信方式の1つ）に対応したMCPクライアントがあること。
:::

:::{div} flow
- 接続先を登録
- ツール一覧を確認
- ツールを呼び出す
- 画面で確認
:::

## 接続先

| 項目 | 値 |
|---|---|
| URL | `http://127.0.0.1:9310/mcp` |
| 通信方式 | Streamable HTTP |

接続できるのは、このパソコンからだけです。`Origin` ヘッダーを付けたリクエストは、このパソコン（`localhost`、`127.0.0.1` など）のページからのものだけを受け付けます。ほかのサイトのWebページからのリクエストは、403で断ります。接続先の名前（`Host` ヘッダー）が `127.0.0.1`、`localhost`、`[::1]` 以外のリクエストも、403で断ります。

## 手順

:::{div} steps
1. MCPクライアントの設定ファイルに、次の内容を追加します。設定ファイルの場所と項目名は、クライアントの説明書で確認してください。次の例は、Claude Codeの `.mcp.json` の形式です。

   ```json
   {
     "mcpServers": {
       "madakecad": {
         "type": "http",
         "url": "http://127.0.0.1:9310/mcp"
       }
     }
   }
   ```

2. MCPクライアントを再起動するか、接続し直します。
3. ツールの一覧に `get_project` などが表示されることを確認します。
4. 図面を編集させた後は、アプリの画面で内容を確認します。
:::

:::{admonition} 結果
:class: result
MCPクライアントから図面を読み取り、編集できます。編集は画面にすぐに反映されます。
:::

:::{warning}
`open_project`、`import_kicad`、`import_dxf` は、開いているプロジェクトを置き換えます。元に戻せません。先に保存してください。`open_project` で開いたファイルは、画面の保存先になります。`import_kicad` と `import_dxf` の後は、保存先が未定になり、前の図面のエージェントとの会話は閉じます。エージェントの応答中は、どのツールもエラーになります。
:::

## ツール一覧

シートを指定しないツールの多くは、先頭のシートが対象です。座標の単位はmmで、用紙の左上が原点です。

### プロジェクトと履歴

| ツール名 | 内容 |
|---|---|
| `get_project` | プロジェクト全体（全シートと全要素）を取得します。 |
| `open_project` | `.mdkproj` を開き、いまのプロジェクトと置き換えます。 |
| `save_project` | プロジェクトを保存します。同じ場所のファイルは上書きします。保存したファイルは、画面の保存先になります。拡張子 `.kicad_sch` と `.dxf` には保存できません。 |
| `get_status` | 保存先のパス、未保存の変更の有無、変更の番号、シート名を取得します。アプリ内のエージェントには、パスを返さず、保存先の有無だけを返します。 |
| `undo` | 直前の編集を取り消します。 |
| `redo` | 取り消した編集をやり直します。 |

### 作図と編集

| ツール名 | 内容 |
|---|---|
| `execute_commands` | 編集コマンドの列を実行します。シート、表題欄、線番、端子台、盤レイアウトも編集できます。 |
| `place_symbol` | シンボルを配置し、ピンの位置を返します。 |
| `transform_entities` | 要素を移動、回転、反転します。部品に接続している配線は追従します（{doc}`/how-to/automation/cli-transform`）。 |
| `draw_wire` | 配線を描きます。 |
| `get_pins` | 配置済みの部品のピンを返します。 |
| `connect_pins` | 2本のピンを名前で指定して配線します。 |
| `place_mate` | コネクタのプラグとソケットを向かい合わせで配置します。 |
| `connect_cable` | 多芯ケーブルを描きます。 |
| `reroute_wires` | 配線を自動で引き直します（{doc}`/how-to/automation/cli-reroute`）。 |
| `arrange_sheet` | 部品を自動で並べ直します（{doc}`/how-to/automation/cli-arrange`）。 |
| `draft_function_sheet` | 機能シートを下書きします（{doc}`/how-to/automation/cli-draft`）。 |
| `check_function_sheets` | 下書きと元の図面のつながりを検算します。 |

### 確認と検証

| ツール名 | 内容 |
|---|---|
| `get_connections` | 接続の一覧と、長さ、端末処理を返します。 |
| `set_connection_data` | 接続の長さと端末処理を記録します。 |
| `get_netlist` | シートのネットの一覧を返します。 |
| `run_verification` | 図面を検証します。 |
| `get_tidy_metrics` | 交差、重なり、グリッド外の件数を返します。 |
| `get_sheet_image` | シートをPNG画像で返します。 |
| `simulate_op` | 直流の電圧と電流を計算します。シートを指定しない場合は、プロジェクト全体の結果を返します。ngspiceが必要です。 |

### シンボル、テンプレート、マクロ

| ツール名 | 内容 |
|---|---|
| `list_symbols` | シンボルの一覧を返します。 |
| `duplicate_symbol` | 既存シンボルを複製した下書きを返します。 |
| `save_user_symbol` | ユーザーシンボルを保存します。元に戻せません。 |
| `delete_user_symbol` | ユーザーシンボルを削除します。元に戻せません。 |
| `list_templates` | 開始テンプレートの一覧を返します。 |
| `apply_template` | 開始テンプレートをシートに適用します。 |
| `list_macros` | 回路マクロの一覧を返します。 |
| `save_macro` | 図面の一部を回路マクロとして保存します。 |
| `apply_macro` | 回路マクロをシートに挿入します。`mirror_x`、`mirror_y` で反転して挿入できます。 |

### PLC、端子台、部品DB

| ツール名 | 内容 |
|---|---|
| `get_plc_assignments` | PLC I/O割付表を返します。 |
| `set_plc_assignments` | PLC I/O割付表を置き換えます。 |
| `generate_plc_sheet` | PLC I/O図面のシートを作成します。 |
| `list_terminal_blocks` | 端子台の一覧を返します。 |
| `get_terminal_chart` | 端子台1台の端子台チャートを返します。 |
| `check_terminal_block` | 端子台の不整合を確認します。 |
| `search_parts` | 部品DBを検索します。 |
| `upsert_part` | 部品を登録または更新します。元に戻せません。 |
| `delete_part` | 部品を削除します。元に戻せません。 |

### 読み込みと書き出し

| ツール名 | 内容 |
|---|---|
| `import_kicad` | KiCadの回路図を読み込み、いまのプロジェクトと置き換えます。 |
| `import_dxf` | DXFの図面を読み込み、いまのプロジェクトと置き換えます。 |
| `export_svg` | シートをSVGに書き出します。 |
| `export_pdf` | シートをPDFに書き出します。 |
| `export_pdf_book` | 表紙、全回路図シート、帳票を1つのPDFに書き出します。 |
| `export_dxf` | シートをDXFに書き出します。 |
| `export_kicad` | シートをKiCadの回路図に書き出します。 |
| `export_report` | 帳票1種類をCSVまたはPDFに書き出します。 |
| `export_bom` | 部品表をCSVに書き出します。 |
| `export_wire_list` | From-To電線リストをCSVに書き出します。 |

### 線番の確定

`execute_commands` ツールで、次の指定ができます。

| コマンド | 指定 | 内容 |
|---|---|---|
| `renumber_wires` | `fixed`（線番の一覧） | この実行で変更しない線番です。 |
| `set_wire_numbers` | `numbers` の各項目の `fixed`（`true` または `false`） | 配線の線番を確定、または解除します。省略すると変わりません。 |

確定した線番は、自動採番で変わりません。指定の方法は{doc}`/how-to/automation/cli-renumber`を参照してください。

## テストケース

```{testcase-links} TC-MCP-001 TC-MCP-002 TC-MCP-003 TC-MCP-004 TC-MCP-005 TC-MCP-006 TC-MCP-007
```
