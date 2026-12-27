# Link APIで図面を読み書きする

HTTPで、起動中のMadakeCADのプロジェクトを読み取り、編集します。APIは、プログラムから操作するための窓口です。

:::{admonition} 前提
:class: prereq
1. MadakeCADを起動し、プロジェクトを開いていること。
2. `curl`（HTTPの要求を送るコマンド）が使えること。
:::

:::{div} flow
- 接続を確認
- 内容を取得
- 編集コマンドを送信
- 変更の通知を受信
:::

接続先は `http://127.0.0.1:9310/api/v1` です。Windows PowerShellでは、`curl` の代わりに `curl.exe` を実行してください。

## 手順

:::{div} steps
1. 接続を確認します。

   ```bash
   curl http://127.0.0.1:9310/api/v1
   ```

2. プロジェクトを取得します。

   ```bash
   curl http://127.0.0.1:9310/api/v1/project
   ```

3. 別のターミナルで、変更の通知の受信を開始します。

   ```bash
   curl -N http://127.0.0.1:9310/api/v1/events
   ```

4. 編集コマンドの配列を送ります。次の例はシートを1枚追加します。

   ```bash
   curl -X POST http://127.0.0.1:9310/api/v1/commands \
     -H "Content-Type: application/json" \
     -d '[{"type":"add_sheet","name":"予備","size":"A3","orientation":"Landscape"}]'
   ```

5. 追加を取り消します。

   ```bash
   curl -X POST http://127.0.0.1:9310/api/v1/undo
   ```
:::

:::{admonition} 結果
:class: result
手順1では、`name`、`version`、`file`（保存先と未保存の変更の有無）を持つJSONが返ります。手順2では `revision`（変更のたびに増える番号）、`project`、`can_undo`、`can_redo` が返ります。手順4では、手順3のターミナルに `event: patch` と変更内容が表示されます。
:::

## 編集コマンドの送信

本文の形式は {doc}`/how-to/automation/cli-exec` と同じです。コマンドは1件ごとに1回の編集になり、結果もコマンドごとに返ります。`/commands?batch=true` に送ると、配列全体が1回の編集になります。途中で失敗した場合は、何も適用されません。

## 回路マクロを反転して挿入する

`/macros/apply` と `/macros/apply-inline` の本文に `"mirror_x": true` を指定すると左右に、`"mirror_y": true` を指定すると上下に反転して挿入します。反転は、基準点を中心に、回転の前に行います。省略した場合は反転しません。

## 変更の通知

`/api/v1/events` は、SSE（サーバーから変更を送り続けるHTTPの方式）で通知します。接続した後の変更が、イベント名 `patch` で届きます。データは、`revision` と `ops`（変更内容の一覧）を持つJSONです。

## エラー

| 状態コード | 内容 |
|---|---|
| 400 | 実行できない要求です。本文に理由が返ります。 |
| 403 | ローカル以外のWebページからの要求、または接続先の名前が `127.0.0.1`、`localhost`、`[::1]` 以外の要求です。 |
| 415 | `Content-Type: application/json` の指定がありません。 |
| 422 | JSONの項目や値が、定義と一致しません。 |

`/commands` の400の本文は、次の形式です。`failed_command_index` は失敗したコマンドの番号（0始まり）、`applied` は適用した件数です。

```json
{
  "error": "sheet not found: 00000000-0000-0000-0000-000000000000",
  "failed_command_index": 0,
  "applied": 0
}
```

`?batch=true` の場合は、`failed_command_index` が `null` で、`applied` が0です。

## ルート一覧

パスは、すべて `/api/v1` で始まります。表では省略しています。`sheet_id` を省略した場合は、多くのルートで先頭のシートが対象です。

:::{warning}
`POST /load`、`/import/kicad`、`/import/dxf` は、開いているプロジェクトを置き換えます。元に戻せません。`path` には絶対パスを指定してください。同じ名前のファイルへの書き出しは、確認せずに上書きします。
:::

### プロジェクトと編集

| メソッド | パス | 内容 |
|---|---|---|
| GET | （`/api/v1` のみ） | 接続を確認します。`file` に、保存先のパス（`path`）と未保存の変更の有無（`unsaved`）が入ります。 |
| GET | `/project` | プロジェクト全体を取得します。 |
| POST | `/commands` | 編集コマンドの配列を実行します。 |
| POST | `/undo` | 元に戻します。対象がなければ `null` が返ります。 |
| POST | `/redo` | やり直します。 |
| GET | `/events` | 変更の通知を受信します（SSE）。 |
| POST | `/save` | `path` にプロジェクトを保存します。拡張子 `.kicad_sch` と `.dxf` には保存できません。`document` に `/api/v1` の `file.recovery_id` を指定すると、別の図面に入れ替わっていた場合は保存せずに400を返します。 |
| POST | `/load` | `path` のプロジェクトを開きます。 |
| GET | `/project/wire-parts` | プロジェクトの電線品番表を取得します。 |
| POST | `/project/wire-parts/csv` | 電線品番表をCSVで置き換えます。 |
| POST | `/project/wire-parts/parse` | 電線品番表のCSVを読み、行の一覧を返します。表は変わりません。 |
| POST | `/export/wire-parts` | 指定した行の一覧を電線品番表のCSVに書き出します。 |

### 確認、検証、作図

| メソッド | パス | 内容 |
|---|---|---|
| GET | `/netlist` | ネットの一覧を取得します。 |
| GET | `/connections` | 接続の一覧と、接続がないデータを取得します。`device`、`strip`、`cable`、`net` で絞り込めます。長さと端末処理は、`/commands` の `set_connection_data`、`set_connection_lengths`、`prune_connection_data`、`set_termination_rules` で変更します。 |
| GET | `/verify` | 図面を検証します。`sheet_id` を省略すると全体が対象です。 |
| GET | `/tidy-metrics` | 交差と重なりの件数を取得します。 |
| GET | `/search` | `q` の語をプロジェクト内で検索します。 |
| GET | `/devices` | 参照記号ごとの機器の一覧を取得します。 |
| POST | `/simulate/op` | 直流の電圧と電流を計算します。`sheet_id` を省略すると、プロジェクト全体の結果を返します。 |
| POST | `/route/reroute` | 配線を引き直します。 |
| POST | `/route/arrange` | 部品を並べ直します。 |
| POST | `/draft/function-sheet` | 機能シートを下書きします。 |
| POST | `/draft/check` | 下書きを検算します。 |
| POST | `/variants/start` | 整え案を比べるためのシートの複製を作成します。 |
| POST | `/variants/finish` | 整え案を採用するか、破棄します。 |

### シンボル、テンプレート、図枠、マクロ

| メソッド | パス | 内容 |
|---|---|---|
| GET | `/symbols` | シンボルの一覧を取得します。 |
| GET | `/symbols/user` | ユーザーシンボルの一覧を取得します。 |
| POST | `/symbols/user/save` | ユーザーシンボルを保存します。 |
| POST | `/symbols/user/delete` | ユーザーシンボルを削除します。 |
| POST | `/symbols/duplicate` | シンボルを複製した下書きを取得します。 |
| GET | `/templates` | 開始テンプレートの一覧を取得します。 |
| POST | `/templates/apply` | 開始テンプレートを適用します。 |
| GET | `/frame-templates` | 図枠の一覧を取得します。 |
| POST | `/frame-templates/save` | ユーザー図枠を保存します。 |
| GET | `/stroke-fonts/{id}` | 同梱の書体の字形を取得します。 |
| GET | `/macros` | 回路マクロの一覧を取得します。 |
| POST | `/macros/build` | 選択した要素からマクロの内容を作成します（保存しません）。 |
| POST | `/macros/save` | 回路マクロを保存します。 |
| POST | `/macros/apply` | 回路マクロを挿入します。 |
| POST | `/macros/apply-inline` | 本文で渡したマクロを挿入します。 |

### 端子台、PLC、盤、部品DB

| メソッド | パス | 内容 |
|---|---|---|
| GET | `/terminals` | 端子台の一覧を取得します。 |
| GET | `/terminals/chart` | `entity_id` の端子台チャートを取得します。 |
| GET | `/terminals/check` | `entity_id` の端子台を確認します。 |
| GET | `/plc/modules` | PLCモジュールの一覧を取得します。 |
| GET | `/plc/assignments` | PLC I/O割付表を取得します。 |
| PUT | `/plc/assignments` | PLC I/O割付表を置き換えます。 |
| POST | `/plc/assignments/import` | 割付表のCSVを読み込みます。 |
| POST | `/plc/generate` | PLC I/O図面を作成します。 |
| GET | `/panel/unplaced` | 盤に配置していない部品を取得します。 |
| GET | `/parts` | 部品DBを検索します。 |
| POST | `/parts` | 部品を登録または更新します。 |
| DELETE | `/parts/{part_no}` | 部品を削除します。 |
| GET | `/wire-parts` | 部品DBの電線品番を取得します。 |
| POST | `/wire-parts` | 部品DBの電線品番を登録します。 |

### 書き出しと読み込み

| メソッド | パス | 内容 |
|---|---|---|
| POST | `/export/svg` | シートをSVGに書き出します。 |
| POST | `/export/pdf` | シートをPDFに書き出します。 |
| POST | `/export/dxf` | シートをDXFに書き出します。 |
| POST | `/export/kicad` | シートをKiCadの回路図に書き出します。 |
| POST | `/export/pdf-book` | 図面一式を1つのPDFに書き出します。`include_reports` を省くと、負荷・電圧降下一覧、保護機器一覧、ハーネス表、マークチューブデータ、電線切断リストを除く9種の帳票が付き、`[]` を指定すると付きません。 |
| POST | `/export/report` | 帳票1種類を書き出します。 |
| POST | `/export/bom` | 部品表をCSVに書き出します。 |
| POST | `/export/wire-list` | From-To電線リストをCSVに書き出します。 |
| POST | `/import/kicad` | KiCadの回路図を読み込みます。 |
| POST | `/import/dxf` | DXFの図面を読み込みます。 |

### AIエージェントと設定

アプリの画面が使うルートです。

| メソッド | パス | 内容 |
|---|---|---|
| POST | `/agent/send` | AIエージェントに指示を送ります。 |
| POST | `/agent/cancel` | 応答を停止します。 |
| GET | `/agent/conversations` | 会話の一覧を取得します。 |
| GET | `/agent/live-turns` | 図面に編集が残っている応答と、残っている編集の数を取得します。 |
| POST | `/agent/undo-turn` | 1回の応答で行った編集を取り消します。 |
| GET | `/agent/detect` | 利用できるClaude Codeを検出します。 |
| GET | `/agent/provider` | AIの接続先の状態を取得します。 |
| PUT、DELETE | `/agent/api-key` | APIキーを保存または削除します。 |
| POST | `/agent/test-connection` | AIの接続先を確認します。 |
| GET | `/agent/events` | AIエージェントの通知を受信します（SSE）。 |
| GET、PUT | `/settings` | アプリの設定を取得または保存します。 |

## テストケース

```{testcase-links} TC-API-001 TC-API-002 TC-API-003 TC-API-004 TC-API-005 TC-API-006
```
