# tools/manual

Sphinx で利用者向けの取扱説明書（`manual/`）と、説明書付きのテスト実施画面（testkit）を作るツール。
説明書は日本語だけで書く（`docs/` の「英語を正本」の規則は、説明書には適用しない）。

## ビルド

```bash
python3.12 -m venv manual/.venv
manual/.venv/bin/pip install -r manual/requirements-dev.txt
manual/.venv/bin/python tools/manual/build.py            # manual と testkit の両方
manual/.venv/bin/python tools/manual/build.py --only manual
```

- 出力: `manual/dist/madakecad-{manual,testkit}-<release>/` と同名の `.zip`。`release` は `package.json` の `version`。
- リポジトリ直下の `dist/` はフロントエンドのビルドが使うので、説明書の出力は `manual/dist/` に置く。
- 作業用の doctrees は `manual/build/`。`manual/.venv/`、`manual/build/`、`manual/dist/` はコミットしない（`manual/.gitignore`）。
- 警告が1つでもあるとビルドは失敗する。外部 URL の script と stylesheet を読む出力もエラーにする（オフラインで開けること）。

## テスト

```bash
manual/.venv/bin/python -m pytest -q -p no:cacheprovider tools/manual/tests
```

`scripts/check-all.sh` は、`manual/.venv` があるときだけ、このテスト（`manual-tools`）とビルド（`manual-build`）を実行する。無いときは理由を付けて SKIP にする。

## テストケース

`tests/manual_cases/TC-<AREA>-<NNN>.md`（`manual/conf.py` の `testcases_dir`）。1件1ファイルで、ファイル名と `id` を同じにする。
`platforms` に書ける値は `macos`、`windows`、`linux`（`conf.py` の `testcases_platforms`）。
前提条件に使うデモデータは `tests/manual_cases/_demo/README.md` に定義する。デモデータは `scripts/seed-demo.sh --app-data` で作る。

説明のページからケースへのリンクは、ページの最後に `testcase-links` を書く。題はケースのファイルから読む。

````markdown
## テストケース

```{testcase-links} TC-FILE-001 TC-FILE-002
```
````

- 無い ID を書くと、ビルドが失敗する。
- ケースの `howto` が別のページを指していると、ビルドが失敗する。
- testkit のビルドだけ、テスト実施画面（`conf.py` の `testcases_page`、既定 `testkit`）の該当ケースへリンクする。

## ページの書き方

| 部品 | 書き方 |
|---|---|
| 前提 | `:::{admonition} 前提` + `:class: prereq` |
| 操作の流れ（1行の図） | `:::{div} flow` の中に箇条書き |
| 手順 | `:::{div} steps` の中に番号付きの箇条書き |
| 結果（緑） | `:::{admonition} 結果` + `:class: result` |
| 注意（赤） | `:::{warning}` |
| 改修中（黄） | `:::{admonition} 改修中` + `:class: wip` |
| 画面写真の予定地 | `:::{admonition} 画面写真（準備中）` + `:class: shot-todo`。本文の先頭に `shots.yaml` の `id` を書く |

見た目は `manual/_static/manual.css` で決める。文章は manual-kit の `ja-help-writing` に従う。

## 画面写真

チュートリアルの20枚（`tutorials-` で始まる項目）を撮りました。残りはまだ撮っていません。撮る画面の一覧は `manual/shots.yaml` です。撮るツールは `tools/manual/manual_shots.py`（Playwright）です。
残りの項目の位置の指定は Vue のコンポーネントから導いたもので、実機では未確認です。

ブラウザを使わずに、一覧の書式、id の重複、`page` の説明のページと `project` の図面があることを確認できます（テストでも確認します）。

```bash
manual/.venv/bin/python tools/manual/manual_shots.py --check
manual/.venv/bin/python tools/manual/manual_shots.py --list
```

### 撮る手順

リポジトリのルートで、次の順に実行します。

```bash
# 1. Playwright と Chromium（最初の1回だけ。説明書のビルドには不要なので requirements には入れていない）
#    インストール済みの Google Chrome を使う場合は、2行目は不要。手順5に --channel chrome を付ける
manual/.venv/bin/pip install playwright
manual/.venv/bin/playwright install chromium

# 2. デモデータを作る（出力先の既定は ~/madakecad-demo）。
#    --app-data は、このMacの部品DBに3件、マクロのフォルダに1件を登録する（撮影に使う。内容の違う登録は上書きしない）
scripts/seed-demo.sh --app-data

# 3. アプリを起動する（別のターミナルで起動したままにする）
npm run tauri dev

# 4. デモプロジェクトを開く
cargo run --manifest-path src-tauri/Cargo.toml -p madake-cli -- open ~/madakecad-demo/demo-conveyor.mdkproj

# 5. 撮る
manual/.venv/bin/python tools/manual/manual_shots.py
```

- 画像は `manual/_images/<id>.png` に出力します。撮れなかった項目は、最後まで実行したあと、終了コード1と理由で分かります。
- 表示言語は、ツールが `GET /api/v1/settings` の応答を差し替えて日本語にします。`PUT` は送らないので、利用者の設定ファイルは変わりません。
- 撮影に使うデータ（部品DBの3件、マクロ「自己保持回路」、計算ケース）は、手順2で入ります。内容は `tests/manual_cases/_demo/README.md` のとおりです。
- 会話履歴、部品DB、マクロには、このMacの実際のデータが表示されます。空のフォルダを利用者フォルダとして起動すると、表示されません。手順2と3を次のように実行します。コミットする前に画像を確認します。

  ```bash
  export CARGO_HOME="$HOME/.cargo" RUSTUP_HOME="$HOME/.rustup" PATH="$HOME/.cargo/bin:$PATH"
  export HOME="$(mktemp -d)"
  scripts/seed-demo.sh --app-data
  npm run tauri dev
  ```

### チュートリアルの20枚

`project` で指定した見本ファイルを、項目ごとに自動で開いて撮ります。手順2と4は不要です。

```bash
manual/.venv/bin/python tools/manual/manual_shots.py --channel chrome --only $(manual/.venv/bin/python tools/manual/manual_shots.py --list | awk '/^tutorials-/{print $1}')
```

- **アプリで開いている図面が、見本ファイルに置き換わります。** 作業中の図面は先に保存します。ほかの項目を続けて撮る場合は、手順4でデモを開き直します。
- 開くのは一時フォルダの写しです。`manual/samples/` のファイルは変わりません。
- 配線直後の画像（`-wired`）は、写しから線番を除いて開きます（`wire_numbers: false`）。
- 見本ファイルを変えた場合は、撮り直します。

### 図面上の操作と番号

項目は、分野ごとのファイル（`manual/shots/<分野>.yaml`）に書きます。図面はキャンバスに描画されるため、部品には画面の要素がありません。図面上の位置は、次の3つで指定します。

| 指定 | 内容 |
|---|---|
| `{device: "K1"}` | 参照記号で部品を指定する。同じ参照記号が複数あるときは、`symbol`（シンボルのid）か `nth` を加える |
| `{entity: "3d096d"}` | 要素のidの末尾で指定する（配線、端子台の線など） |
| `{paper: [x, y]}`、`{paper: [x1, y1, x2, y2]}` | 用紙上の位置か範囲（mm） |

- `click`、`right_click`、`double_click`、`hover`、`drag`（`to` に終点）、`view`（範囲を拡大して表示）、`marks` で使えます。
- `script` は、画面の操作で作れない状態だけに使います。使った理由を項目のコメントに書きます。
- `clip` と `clip_pad` で、ダイアログやパネルだけの画像にできます。

### 複数のアプリで並列に撮る

アプリが開ける図面は1つです。並列に撮る場合は、利用者フォルダとポートを変えてアプリを複数起動し、`--api` で使うアプリを指定します。画面（Vite）は1つを共有します。

```bash
npm run dev
HOME=<空のフォルダ1> MADAKE_MCP_PORT=9311 src-tauri/target/debug/madake-cad
manual/.venv/bin/python tools/manual/manual_shots.py --channel chrome --api http://127.0.0.1:9311/api/v1 --only <id> ...
```

### 通常の実行では撮らない項目

`manual:` がある項目は、手での操作が必要か、開いている図面を書き換えるため、通常の実行では `skipped` と表示して飛ばします。
理由は `--list` で確認できます。

- 図面を書き換える項目（`panel-balloon`、`simulation-ratings-findings`、`import-dxf-wire-layer`）は、`--only <id>` で指定すると自動で撮れます。撮ったら手順4でデモを開き直します。`import-dxf-wire-layer` は最後に撮ります。
- 図面上の操作が必要な項目は、`--interactive --only <id> ...` で実行します。ブラウザが表示されるので、操作してからターミナルで `Enter` を押します。図面を変えた場合は、デモを開き直します。
- AIの応答が必要な項目（`agent-variants-panel`、`agent-stop-button`、`agent-undo-button`）は、AIプロバイダーが使える状態で、同じく `--interactive` で撮ります。
- FreeCADアドオンの画面（説明のページの `freecad-` で始まる枠のうち、`freecad-mad-` 以外の7件）は、このツールでは撮れません。FreeCADで手で撮ります。

### 撮ったあと

ページの「画面写真（準備中）」の枠を、画像に置き換えます。

````markdown
```{image} /_images/<id>.png
:alt: 画像の内容を1文で書く
```
````

置き換えたら、`manual/.venv/bin/python tools/manual/build.py` で確認し、画像とページを一緒にコミットします。

## 由来

claude-dev-kit の manual-kit 0.2.0（スキル `user-manual` の `scaffold/`）から取り込んだ。

- パスの変更: `tools/` → `tools/manual/`、`tests_tools/` → `tools/manual/tests/`、`tests/cases/` → `tests/manual_cases/`、`requirements*.txt` と `.textlintrc` → `manual/`。
- 出力先の変更: `dist/` → `manual/dist/`、`build/` → `manual/build/`。
- 追加: `testcases.py` の `testcase-links` ディレクティブと、設定値 `testcases_page`、`testcases_links`。そのテスト（`tests/test_testcases_ext.py`）。
- 取り込んだツールのテストは、元のテストの書き方のままにしている。このリポジトリの「テスト=詳細仕様設計書」の規則（仕様文、`scripts/gen_spec.py`）の対象外である。
- 追加: manual-kit 0.2.0 のスキル `manual-screenshots` から `manual_shots.py`、`marks.js`、`tests/test_manual_shots.py` を取り込んだ。出力先は `manual/_images/`、一覧は `manual/shots.yaml`。ログインする役割は無い（全項目が `role: none`）。
- `manual_shots.py` の変更:
  - 項目のキー `page`（説明のページ）と `manual`（通常の実行では撮らない理由）。
  - 位置の指定 `css`、`within`、`has_text`、`exact`。
  - 手順 `press`、`upload`、`prompt` と、`click` の `modifiers`。
  - 設定 `app_settings`（設定の応答の差し替え。`PUT` は送らない）、`local_storage`、`ready`。
  - `marks` は省略できる（番号の無い画面写真）。
  - 図面を開いて撮るキー `project`、`wire_numbers` と、画像にする範囲 `clip`。設定 `api_url`（図面を開く Link API の場所）。
  - 図面上の位置の指定（`drawing.js`）、手順 `right_click`、`double_click`、`hover`、`drag`、`view`、`script`、キー `clip_pad`、一覧の分割 `include`、オプション `--api`。
  - オプション `--check`、`--list`、`--interactive`、`--channel`（使うブラウザ）。
- `tests/test_manual_shots.py` の変更: 同梱の見本を読むテストを、`manual/shots.yaml` を読むテストに置き換え、追加した機能のテストを足した。
