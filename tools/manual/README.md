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
前提条件に使うデモデータは `tests/manual_cases/_demo/README.md` に定義する。デモデータを作るコマンドはまだ無い。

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

まだ撮っていない。撮る画面の一覧は `manual/shots.yaml` に用意してある（manual-kit の `manual-screenshots` の書式。`page` は、その画像を載せる説明のページを示す独自のキー）。
撮るときは、`npm run tauri dev` で起動したアプリにデモプロジェクトを開き、`http://localhost:1420` を対象に `manual_shots.py` を実行する。
出力先は `manual/_images/<id>.png`。撮ったら、ページの「画面写真（準備中）」の枠を画像に置き換える。
`manual_shots.py` はまだこのリポジトリに取り込んでいない。

## 由来

claude-dev-kit の manual-kit 0.2.0（スキル `user-manual` の `scaffold/`）から取り込んだ。

- パスの変更: `tools/` → `tools/manual/`、`tests_tools/` → `tools/manual/tests/`、`tests/cases/` → `tests/manual_cases/`、`requirements*.txt` と `.textlintrc` → `manual/`。
- 出力先の変更: `dist/` → `manual/dist/`、`build/` → `manual/build/`。
- 追加: `testcases.py` の `testcase-links` ディレクティブと、設定値 `testcases_page`、`testcases_links`。そのテスト（`tests/test_testcases_ext.py`）。
- 取り込んだツールのテストは、元のテストの書き方のままにしている。このリポジトリの「テスト=詳細仕様設計書」の規則（仕様文、`scripts/gen_spec.py`）の対象外である。
