# tools/manual

Sphinx で利用者向けの取扱説明書（`manual/`）と、説明書付きのテスト実施画面（testkit）を作るツール。
説明書の原文は日本語で書く（`docs/` の「英語を正本」の規則は、説明書には適用しない）。英語版は原文の訳で、ページの構成と URL は同じである（「英語版」を参照）。

## ビルド

```bash
python3.12 -m venv manual/.venv
manual/.venv/bin/pip install -r manual/requirements-dev.txt
manual/.venv/bin/python tools/manual/build.py            # manual、testkit、manual-en のすべて
manual/.venv/bin/python tools/manual/build.py --only manual
```

- 出力: `manual/dist/madakecad-{manual,testkit,manual-en}-<release>/` と同名の `.zip`。`release` は `package.json` の `version`。
- リポジトリ直下の `dist/` はフロントエンドのビルドが使うので、説明書の出力は `manual/dist/` に置く。
- 作業用の doctrees は `manual/build/`。`manual/.venv/`、`manual/build/`、`manual/dist/` はコミットしない（`manual/.gitignore`）。
- 警告が1つでもあるとビルドは失敗する。外部 URL の script と stylesheet を読む出力もエラーにする（オフラインで開けること）。

## テスト

```bash
manual/.venv/bin/python -m pytest -q -p no:cacheprovider tools/manual/tests
```

`scripts/check-all.sh` は、`manual/.venv` があるときだけ、このテスト（`manual-tools`）、ビルド（`manual-build`）、英語の訳の検査（`manual-english`）を実行する。無いときは理由を付けて SKIP にする。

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

全分野のページの画面写真を撮りました。撮る画面の一覧は、共通の設定が `manual/shots.yaml`、分野別の項目が `manual/shots/*.yaml` です。撮るツールは `tools/manual/manual_shots.py`（Playwright）です。
帳票の出力例（`reports-*-output.png`）の作り方は `manual/shots/reports.yaml` の先頭に、FreeCAD の画面の撮り方は下の節に書いています。

ブラウザを使わずに、一覧の書式、id の重複、`page` の説明のページと `project` の図面があることを確認できます（テストでも確認します）。

```bash
manual/.venv/bin/python tools/manual/manual_shots.py --check
manual/.venv/bin/python tools/manual/manual_shots.py --list
```

### 撮る手順

**撮影専用のアプリを、空の利用者フォルダと別のポートで起動して撮ります。** 撮影では、アプリで開いている図面が見本ファイルの写しに置き換わり、マクロと部品が登録されます。普段のアプリ（9310）は、既定では指定できません。

```bash
# 1. Playwright（最初の1回だけ。説明書のビルドには不要なので requirements には入れていない）
#    インストール済みの Google Chrome を使う。Chromium を使う場合は playwright install chromium を実行し、--channel を省く
manual/.venv/bin/pip install playwright

# 2. アプリをビルドし、画面（Vite）を起動する（別のターミナルで起動したままにする）
(cd src-tauri && cargo build -p madake-cad)
npm run dev

# 3. 空の利用者フォルダに撮影用のデータを入れ、アプリを起動する（別のターミナルで起動したままにする）
export CARGO_HOME="$HOME/.cargo" RUSTUP_HOME="$HOME/.rustup" PATH="$HOME/.cargo/bin:$PATH"
export HOME="$(mktemp -d)"
scripts/seed-demo.sh --app-data
MADAKE_MCP_PORT=9311 src-tauri/target/debug/madake-cad

# 4. 撮る（--only で項目を指定できる）
manual/.venv/bin/python tools/manual/manual_shots.py --channel chrome --api http://127.0.0.1:9311/api/v1 --only <id> ...
```

- 画像は `manual/_images/<id>.png` に出力します。撮れなかった項目は、最後まで実行したあと、終了コード1と理由で分かります。
- 図面は、項目の `project` で指定した見本ファイルの写しを自動で開きます。`manual/samples/` のファイルは変わりません。配線直後の画像（`-wired`）は、写しから線番を除いて開きます（`wire_numbers: false`）。
- 表示言語は、ツールが `GET /api/v1/settings` の応答を差し替えて日本語にします。`PUT` は送りません。
- `import-` の項目が読み込むファイルは、手順3では作成されません。作り方は `manual/shots/import.yaml` の先頭にあります。
- 見本ファイルか画面の文言を変えた場合は、撮り直します。コミットする前に画像を1枚ずつ確認します。

### 図面上の操作と番号

項目は、分野ごとのファイル（`manual/shots/<分野>.yaml`）に書きます。図面はキャンバスに描画されるため、部品には画面の要素がありません。図面上の位置は、次の3つで指定します。

| 指定 | 内容 |
|---|---|
| `{device: "K1"}` | 参照記号で部品を指定する。同じ参照記号が複数あるときは、`symbol`（シンボルのid）か `nth` を加える |
| `{entity: "3d096d"}` | 要素のidの末尾で指定する（配線、端子台の線など） |
| `{paper: [x, y]}`、`{paper: [x1, y1, x2, y2]}` | 用紙上の位置か範囲（mm） |

- `click`、`right_click`、`double_click`、`hover`、`drag`（`to` に終点）、`view`（範囲を拡大して表示）、`marks` で使えます。
- `script` は、画面の操作で作れない状態だけに使います。使った理由を項目のコメントに書きます。
- `marks` の `to` に別の要素を指定すると、2つの要素を囲む1つの枠になります。1つの手順で複数の欄を入力する場合に使います。
- `clip` と `clip_pad` で、ダイアログやパネルだけの画像にできます。リボンのボタンは、`clip: marks` で番号の周辺だけにします。

### 複数のアプリで並列に撮る

アプリが開ける図面は1つです。並列に撮る場合は、利用者フォルダとポート（9311、9312…）を変えて手順3のアプリを複数起動し、`--api` で使うアプリを指定します。画面（Vite）は1つを共有します。

FreeCADアドオンの画面（`freecad-` で始まる画像のうち、`freecad-mad-` 以外の7件）は、このツールでは撮れません。次の手順で撮ります。

### FreeCADアドオンの画面

`tools/manual/freecad_shots.py` が、専用のFreeCADを起動し、アドオンのパネルのボタンを操作して7枚を撮ります。番号の見た目は `marks.js` に合わせています。
確認したのは macOS の FreeCAD 26.3 です。

```bash
# 空の利用者フォルダでアプリを起動する（画面は npm run dev を使う）
HOME=<空のフォルダ> MADAKE_MCP_PORT=9316 src-tauri/target/debug/madake-cad
python3 tools/manual/freecad_shots.py --port 9316
```

- **指定したポートのアプリは、開いている図面が `manual/samples/10-conveyor-panel.mdkproj` の写しに置き換わります。** 部品DBには撮影用の部品を登録します。普段のアプリ（9310）は指定できません。
- FreeCADは一時フォルダを利用者フォルダにして起動し、終了後に削除します。普段の設定とアドオンは使いません。画面にウィンドウは表示されません。
- 画面に表示するパス（図面、3Dモデル）は `/tmp/madakecad-demo` です。撮影の記録は `/tmp/madakecad-demo/shots-report.txt` です。
- 接続の画像の［Port］は、接続したあとに初期値の9310に戻して撮ります。
- FreeCADの実行ファイルは `--freecad` で指定できます。

### 撮ったあと

新しい画像は、ページの手順の前に置きます。

````markdown
```{image} /_images/<id>.png
:alt: 画像の内容を1文で書く
```
````

`manual/.venv/bin/python tools/manual/build.py` で確認し、画像とページを一緒にコミットします。

## 英語版

| もの | 場所 |
|---|---|
| 訳 | `manual/locales/en/LC_MESSAGES/manual.po`（日本語の文がキー。同じ文は1回だけ訳す） |
| 文章の決まりと用語 | `manual/locales/en/GUIDE.md` |
| 画像 | `manual/_images/en/`（日本語の画像と同じファイル名） |
| 見本ファイル | `manual/samples/en/`（`strings.json` の語で日本語の見本から作る） |

日本語のページを変更したら、同じコミットで訳も更新します。

```bash
manual/.venv/bin/python tools/manual/translate.py --todo <フォルダ>   # 訳のない文を分野ごとに書き出す
manual/.venv/bin/python tools/manual/translate.py --fill <ファイル>   # {"ja": 日本語の文, "en": 訳} の行を取り込む
manual/.venv/bin/python tools/manual/translate.py --check            # 訳の抜けと、古い manual.po を検出する
manual/.venv/bin/python tools/manual/english_samples.py              # 見本ファイルを変更したとき
```

- 画面の文字は、アプリの英語表示（`src/locales/en.json`）と同じにします。`--check` は、［］で囲んだ画面の文字が `en.json` と違う訳と、日本語が残った訳も検出します。わざと残す日本語は `translate.py` の `KEPT` に追加します。
- 手動テストケースは日本語だけです。英語版のページには、テストケースの一覧を表示しません。
- 画面写真は、手順4に `--lang en` を付けて撮ります。操作の対象は `en.json` などの対応から英語に置き換わります。対応がない文字は `manual/locales/en/shots.yaml` に追加します。FreeCADアドオンの画面は、`freecad_shots.py` に `--lang en` を付けて撮ります。
- 帳票の画像（`reports-*-output.png`）は、`manual/samples/en/` の見本から、`manual/shots/reports.yaml` の手順で作ります。
- 帳票の見出し、図枠の見出し、検証メッセージは、表示言語が日本語以外の場合は英語です。`madake` の出力の言語は `--lang` で指定します（指定しなければ日本語）。コマンドの実行や帳票の作成を断るエラーなど、一部の文章は日本語のままです。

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
