# tools/site

GitHub Pages で公開するサイトのビルド。外部のライブラリは使わない（Python 3.11以降の標準ライブラリだけ）。

| もの | 場所 |
|---|---|
| 文章 | `site/en.html`（既定、`/`）、`site/ja.html`（`/ja/`）。両方を同じコミットで変更する |
| 見た目、画像 | `design/opendesign/site/`（`site.css`、`site.js`、`assets/`）と `design/opendesign/tokens.css` |
| 冒頭の図面 | `site/sheet.svg`。サンプル回路05を `madake export svg` で書き出したもの |
| そのまま公開するファイル | `site/public/`。Google Search Console の所有権の確認用ファイル（`google*.html`）を置く。登録後も削除しない。削除すると所有権の確認が無効になる |
| アクセス解析のタグ | `site/analytics.html`。`--release` を指定したビルドだけで、トップページと取扱説明書の全ページに入れる。配布するオフラインの説明書には入れない |
| 出力 | `site/dist/`（コミットしない） |

## ビルドと確認

```bash
python3 tools/site/build.py                                                   # 仮のダウンロードリンクで確認
python3 -m unittest discover -s tools/site/tests
python3 -m http.server 5202 --bind 127.0.0.1 --directory site/dist
```

- `--manual-ja`、`--manual-en` に、`tools/manual/build.py` の出力フォルダを指定すると（日本語は `madakecad-manual-<release>`、英語は `madakecad-manual-en-<release>`）、取扱説明書を `/ja/manual/`、`/manual/` に置き、リンク先のページがあることを確認する。`--manual-en` を省略すると、英語のページから日本語の取扱説明書へリンクする。
- `--release` に `gh release view --json tagName,publishedAt,assets` の出力を指定すると、公開用のリンクになる。v0.5.0 以前のリリースと、インストーラーがそろっていないリリースではエラーになる（v0.5.0 はサンプル回路を開けない）。
- サイトと取扱説明書のページの一覧を `sitemap.xml` に書き出す。
- 検索エンジン向けの情報を入れる。トップページには、言語ごとのURL、共有用の画像、ソフトウェアの情報（JSON-LD）を入れる。取扱説明書の各ページには、正規のURL、日本語と英語の対応、説明文（見出しの直後の段落。段落がないページは `site/descriptions.json`）、階層（パンくずリスト）を入れる。取扱説明書の索引と検索のページは、検索結果に表示しない。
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

## チャットの録画

`design/opendesign/site/assets/chat-en.gif` と `chat-ja.gif` は、README とサイトで共有する。静止画の `chat-en.webp` と `chat-ja.webp` は、停止中に表示する。画面が変わったときは、次の条件で録画し直す（2026-12-29の録画と同じ条件）。

- アプリ: 空の利用者フォルダと、普段と別のポート（`MADAKE_MCP_PORT`）で起動する。画面はブラウザ（幅1200、高さ750）で開き、プロパティパネルを閉じる。手順は `tools/manual/README.md` の「撮る手順」と同じ。
- AI: Claude Code。個人の設定が入らないように `--setting-sources ""` を付けて実行する。英語版は、設定の知識ファイルで英語の応答を指定する。
- 図面: A4横の空のシート。
- 指示（英語）: `Draw a 24 V DC start/stop circuit: stop button PB1, start button PB2, relay K1 with a self-holding contact, and a run lamp PL1.`
- 指示（日本語）: `DC24Vの運転、停止回路を作図して。停止ボタンPB1、起動ボタンPB2、自己保持のリレーK1、運転表示灯PL1を使う。`
- 編集: 図面が変わる前後だけを残し、入力は2倍速にする。最後に、完成した回路を拡大して4秒表示する。30秒以内、毎秒8コマにする。
- 作図の時間が変わった場合は、README とサイトに書いた秒数（英語版は55秒、日本語版は60秒）も変更する。
