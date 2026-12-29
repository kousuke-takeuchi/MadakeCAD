# 調査: ランディングページの参考にした製品サイトとREADME

日付: 2026-12-29 · 英語(正本): [2026-12-29-landing-and-readme.md](2026-12-29-landing-and-readme.md)

## 目的

MadakeCADのランディングページをGitHub Pagesに用意し、READMEを作り直す。同種のプロジェクトのページの順序と、決定した内容を記録する。
文章は要約であり、他のプロジェクトの文章、画像、ロゴは使わない。

- サイトは表示画面ではなくページの文字で読んだ。節の順序もその文字による。
- 「未読」は、ページが要求を断ったか、サーバーが応答しなかったものである。

## 出典

| 種類 | 出典 | 読んだ範囲 |
|---|---|---|
| オープンソースのCAD、EDA | [KiCad](https://www.kicad.org/)、[ダウンロード](https://www.kicad.org/download/) | 読んだ |
| | [FreeCAD](https://www.freecad.org/)、[ダウンロード](https://www.freecad.org/downloads.php) | 読んだ |
| | [QElectroTech](https://qelectrotech.org/) | 読んだ。産業用電気図面の自由ソフトウェアで、最も近い製品 |
| | [LibrePCB](https://librepcb.org/)、[ダウンロード](https://librepcb.org/download/) | 読んだ |
| | [OpenSCAD](https://www.openscad.org/) | 読んだ |
| デスクトップアプリ | [Yaak](https://yaak.app/)、[GitButler](https://gitbutler.com/)、[Spacedrive](https://spacedrive.com/)、[Jan](https://jan.ai/)、[Zed](https://zed.dev/) | 読んだ。JanとZedは終わりの部分が切れていた |
| 商用の電気CAD | [EPLAN Electric P8](https://www.eplan.com/de-en/products/eplan-electric-p8) | 英語のページを読んだ |
| | [AutoCAD Electrical ツールセット](https://www.autodesk.com/jp/products/autocad-electrical/overview) | ページは未読(403)。検索結果の抜粋だけ |
| | [ACAD-DENKI](https://mono.ipros.com/product/detail/2000930742)、[ECAD DCX](https://pr.mono.ipros.com/ecad-sol/product/detail/2001500250/) | メーカーのサイトは未読。製品紹介ページの検索結果の抜粋だけ |
| README | [KiCad](https://github.com/KiCad/kicad-source-mirror)、[FreeCAD](https://github.com/FreeCAD/FreeCAD)、[LibrePCB](https://github.com/LibrePCB/LibrePCB)、[QElectroTech](https://github.com/qelectrotech/qelectrotech-source-mirror)、[OpenSCAD](https://github.com/openscad/openscad)、[Yaak](https://github.com/mountain-loop/yaak)、[Jan](https://github.com/janhq/jan)、[GitButler](https://github.com/gitbutlerapp/gitbutler)、[Zed](https://github.com/zed-industries/zed) | 見出し、長さ、画像とバッジの数を調べた |

## サイトの構成

| 項目 | 結果 | 該当するサイト |
|---|---|---|
| 最初の画面 | 製品の種類を示す1行、1文か2文の説明、ダウンロードのボタン、2つ目のボタン(文書か画像) | QElectroTech、FreeCAD、LibrePCB、Yaak |
| ボタンの下の情報 | 対応OS。版とライセンスを添える例もある | QElectroTech(版、OS、ライセンス)、Yaak(OS) |
| 主な画像 | 最初の文の直後に、画面か図面 | KiCad、QElectroTech、Yaak |
| 本文の順序 | 1機能に1区画と1画像。利用者の作業の順(回路図、基板、3D) | KiCad、LibrePCB、QElectroTech |
| ダウンロード | OSごとにまとめ、次にCPUとファイル形式。一覧の上に版を示す | FreeCAD、LibrePCB |
| 注意 | 署名の状態と実行権限の案内をファイルの近くに置く。不安定版は業務に使わないよう明記 | LibrePCB、FreeCAD |
| 自動化とAI | 実際のコマンド名やプロトコル名を示す専用の区画 | QElectroTech(MCP)、LibrePCB(CLI)、Yaak(エージェント) |
| ページの終わり | 文書、ソースコード、ライセンス、コミュニティへのリンク | 大半のサイト |
| 言語の切り替え | 言語の一覧を表示し、言語ごとにURLを分ける | FreeCAD、QElectroTech |
| 寄付、お知らせ、推薦文、利用者数 | 多くのサイトにある | KiCad、FreeCAD、Yaak、Jan |

## READMEの構成

| 項目 | 結果 | 該当するREADME |
|---|---|---|
| 長さ | 多くは300から800語。長いものはビルド手順か機能の一覧を含む | Zed 300、KiCad 383、GitButler 456、FreeCAD 533、Yaak 560、LibrePCB 730、Jan 755。OpenSCAD 1789、QElectroTech 2982 |
| 順序 | 概要、インストール、機能、ビルド、貢献、ライセンス | LibrePCB、Jan、Yaak |
| これまでのMadakeCADのREADME | 1332語、バッジ7個。`docs/`の章と重なる長い機能説明 | - |

## 用語

日本語の用語は`design/opendesign/DESIGN.md`と取扱説明書に合わせる。回路図、線番、端子台、部品表、帳票、検証、盤レイアウトを使う。
商用製品の抜粋でも、同じものに同じ語を使っている。線番(Autodesk)、部品表、帳票、端子台表(ECAD DCX)、端子図、部品表(EPLAN)。
EPLANは帳票を実際のページの画像(部品表、PLC接続図、図形の帳票)で見せている。図面一式の見せ方はこれに合わせた。

## 決定

| 項目 | 決定 | 理由 |
|---|---|---|
| 最初の1行 | 製品の種類を書く。制御盤と装置の電気図面を作成するCAD | 来訪者が分野をすぐに判断できる |
| 1つ目の画像 | MadakeCADが書き出したサンプル回路「正逆転」。ボタンで一部を拡大する(接点の参照、線番、端子台、表題欄) | 電気設計者は図面で道具を判断する。模型ではなく製品の出力を使う |
| 2つ目の画像 | サンプル「コンベヤ制御盤」から1つのコマンドで書き出した図面一式のページ | 宣伝文なしで帳票を示せる |
| 順序 | 図面、出力、検証とその限界、PLCと盤、サンプル回路、AIと自動化、データ交換、ダウンロード、注意事項 | 作業の順 |
| 限界 | ページとREADMEに独立した節を設ける | 図面を設備に使う。LibrePCBとFreeCADも注意をファイルの近くに置く |
| ダウンロード | 実際のリリースのファイル形式を、OSごとの1つの表で示す | FreeCAD、LibrePCB |
| 言語 | 日本語は`/`、英語は`/en/`。見出し部にリンク | FreeCAD、QElectroTech。自動の転送はしないので、リンク先はいつも同じページである |
| 載せないもの | 寄付、お知らせ、推薦文、利用者数、製品名を挙げた比較表、動く背景 | 資料がないか、来訪者の役に立たない |
| README | バッジは3個まで、最初の見出しの前に画像1枚、短い機能説明、章の表。詳細は`docs/`に置く | 上のREADMEの長さと、このプロジェクトの文書の規則 |
| 言語 | 既定は英語(`/`)、日本語は`/ja/`。2つのページは互いにリンクする | 利用者の指示(2026-12-29) |
| 公開の順番 | 新しいリリースを先に公開し、次にサイトを公開する。0.5.0以前のリリースではビルドを停止する | 利用者の決定(2026-12-29)。v0.5.0はサンプルを開けない |

## リリースとサンプル回路

2026-12-29に確認した。最新のリリースはv0.5.0(2026-10-26)である。保存形式は19まで読み込み、それより新しいファイルは断る。
サンプル回路10件の形式は46なので、**v0.5.0では開けない**。10月以降に作った機能(自動保存、タイマ、計算ケースなど)も入っていない。
そのリリースとこのページの間には834件のコミットがある。ページとREADMEはソースコードの内容を説明するので、ページの公開前に新しいリリースが必要である。
それまでは、サンプルを開くにはソースからのビルドが必要だとREADMEに書く。

## 事実の確認方法

| 記載 | 確認 |
|---|---|
| 同梱シンボル74種 | 現在のコードの`GET /api/v1/symbols`が74件を返した |
| サンプルを開いて検証できる | サンプル10件に`madake open`と`madake verify`、サンプル01と05に`madake sim`を実行(ngspiceあり)。結果は下の表 |
| 24ページの図面一式 | サンプル10に`madake export pdf-book`を実行し、24ページを確認。表紙、シート6枚、帳票17ページ |
| リリースのファイル | `gh release view v0.5.0` |
| プロバイダの確認状況 | `docs/09-ai-assistant.md`(模擬サーバーだけで試験した経路がある) |
| 未確認 | WindowsとLinuxでのリリースのインストール |

サンプル回路に`madake verify`を実行した結果。どのサンプルでも、評価しなかった項目が表示される。主な理由は、長さや定格が未入力のためである。

| サンプル | エラー | 警告 |
|---|---|---|
| 01、02、03、06、08 | 0 | 0 |
| 04、05、07 | 0 | 1(電源の使わないN端子) |
| 09 | 0 | 6(使わないPLCの端子、PLC出力で切り替える負荷に電源から到達できない) |
| 10 | 0 | 5(同じ理由) |
