# tools/site

GitHub Pages で公開するサイトのビルド。外部のライブラリは使わない（Python 3.11以降の標準ライブラリだけ）。

| もの | 場所 |
|---|---|
| 文章 | `site/en.html`（既定、`/`）、`site/ja.html`（`/ja/`）。両方を同じコミットで変更する |
| 見た目、画像 | `design/opendesign/site/`（`site.css`、`site.js`、`assets/`）と `design/opendesign/tokens.css` |
| 冒頭の図面 | `site/sheet.svg`。サンプル回路05を `madake export svg` で書き出したもの |
| 出力 | `site/dist/`（コミットしない） |

## ビルドと確認

```bash
python3 tools/site/build.py                                                   # 仮のダウンロードリンクで確認
python3 -m unittest discover -s tools/site/tests
python3 -m http.server 5202 --bind 127.0.0.1 --directory site/dist
```

- `--manual-ja`、`--manual-en` に、`tools/manual/build.py` の出力フォルダを指定すると（日本語は `madakecad-manual-<release>`、英語は `madakecad-manual-en-<release>`）、取扱説明書を `/ja/manual/`、`/manual/` に置き、リンク先のページがあることを確認する。`--manual-en` を省略すると、英語のページから日本語の取扱説明書へリンクする。
- `--release` に `gh release view --json tagName,publishedAt,assets` の出力を指定すると、公開用のリンクになる。v0.5.0 以前のリリースと、インストーラーがそろっていないリリースではエラーになる（v0.5.0 はサンプル回路を開けない）。
- 外部のファイルの読み込み、ないファイルやアンカーへのリンクもエラーになる。

## 公開

`.github/workflows/pages.yml` がビルドと公開を行う。はじめに1回だけ、リポジトリの設定を変更する。

1. 新しいリリースを公開し、Release ワークフローがインストーラーを添付するまで待つ。
2. ［Settings］＞［Pages］の［Source］を［GitHub Actions］にする。
3. ［Settings］＞［Secrets and variables］＞［Actions］＞［Variables］に `PUBLISH_SITE` を追加し、値を `true` にする。
4. ［Actions］＞［Public site］＞［Run workflow］を実行する。

5. `README.md` と `README.ja.md` から、v0.5.0 が古いという「お知らせ」を削除する。

以後は、サイトの変更が `master` に入ったときと、リリースのインストーラーができたときに、自動で公開する。
取扱説明書とサンプルのファイルは、最新のリリースのタグから作る。`master` の新しい形式のサンプルは、公開中のアプリで開けないため。
