<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/lockup-dark.png">
  <img src="docs/images/lockup-light.png" alt="MadakeCAD" width="300">
</picture>

**制御盤と装置の電気図面を作成する、オープンソースのデスクトップCADです。**

JIS C 0617の図記号で回路図を作成し、1つのプロジェクトファイルから配線の検証、回路の計算、帳票の出力ができます。

[![CI](https://github.com/kousuke-takeuchi/MadakeCAD/actions/workflows/ci.yml/badge.svg)](https://github.com/kousuke-takeuchi/MadakeCAD/actions/workflows/ci.yml)
![Status](https://img.shields.io/badge/status-alpha-orange)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](#ライセンス)

[ダウンロード](#インストール) · [クイックスタート](#クイックスタート) · [取扱説明書](manual/index.md) · [ドキュメント](#ドキュメント) · [English](README.md)

<img src="manual/_images/tutorials-forward-reverse-finished.png" alt="MadakeCADで作成した電動機の正逆転回路。左に主回路、右に24Vの制御回路があり、線番、線径、接点の参照、JISの表題欄が表示されている" width="860">

*サンプル回路05、三相電動機の正逆転回路です。サンプルのデータはすべて架空のものです。*

</div>

## チャットで作図

必要な回路をチャットに入力します。AIがシンボルの配置、配線、線番の付与、検証を行います。作成した図面は、手作業で編集することも、元に戻すこともできます。

<div align="center">
<img src="design/opendesign/site/assets/chat-ja.gif" alt="画面の録画。チャットに運転、停止回路の作図を指示すると、押しボタン、リレー、表示灯、配線が順番に図面に追加される" width="860">

*Claude Codeで録画しました。待ち時間はカットしています。実際の作図時間は約60秒です。AIの結果は毎回異なるため、図面の内容を確認してください。*
</div>

## 特徴

- **回路図**: JIS C 0617 / IEC 60617系のシンボル74種を同梱しています。シンボルエディタ、ゾーンと表題欄と改訂欄のあるJIS図枠、複数シートに対応しています。
- **図面上の電線情報**: 線番、電線ごとの線色と線径、ケーブル、ハーネス、端子台を扱います。リレーのコイルには、接点のシートとゾーンの一覧を表示します。
- **検証**: 未接続のピン、参照記号の重複、ネットの矛盾、許容電流、電圧降下、ヒューズと遮断器の定格を確認します。判定できなかった項目は、合格ではなく「未評価」と表示します。
- **シミュレーション**: [ngspice](https://ngspice.sourceforge.io/)で直流の動作点を計算します。接点はコイルに連動します。単相と平衡三相の交流は計算式で求めます。
- **PLC I/Oと盤レイアウト**: 割付表からI/O図面を生成します。盤レイアウトのシートでは、レール、ダクト、部品を配置し、部品表と同じ番号のバルーンを付けます。
- **14種類の帳票**: From-To電線リスト、端子台チャート、端子接続図、部品表、ケーブル一覧、マークチューブデータなどを出力します。回路図と合わせて1つのPDFに出力できます。端子接続図を除く帳票は、CSVでも出力できます。
- **AIアシスタント、MCP、REST API、CLI**: どの編集も手作業と同じコマンドで実行するため、元に戻せます。
- **データ交換**: KiCadの回路図とDXFの読み込みと書き出しに対応しています。FreeCADと部品、電線長を連携するアドオンもあります(動作の確認は、macOSのFreeCAD 26.3だけ)。

<div align="center">
<img src="docs/images/drawing-set.png" alt="24ページの図面一式のうち8ページ。表紙、主回路、制御回路、盤レイアウト、電線リスト、端子台チャート、端子接続図、部品表" width="860">

*サンプル回路10「コンベヤ制御盤」から`madake export pdf-book`で書き出した24ページのうち、8ページです。*
</div>

## ご利用の前に

- **アルファ版です。** 保存形式は今後も変わります。新しいバージョンでは古いファイルを開けますが、古いバージョンでは新しいファイルを開けません。
- 検証の結果は、図面の確認を助けるものです。安全に関わる判断は、設計者が図面を確認して行ってください。
- 不平衡の三相、突入電流と始動電流、短絡電流、過渡現象、タイマの遅れ時間、ヒューズと遮断器の動作特性は計算しません。詳しくは[制限](docs/06-verification-simulation.ja.md#制限)を参照してください。
- `.dwg`とEPLANのプロジェクトファイルは読み込めません。DXFの読み込みでは、配線、線番、文字を取り込みます。ほかのCADのシンボルは変換しません。
- インストーラーには、AppleとMicrosoftの署名がありません。初回の起動時に、OSの警告が表示されます。

## インストール

[最新のリリース](https://github.com/kousuke-takeuchi/MadakeCAD/releases/latest)からインストーラーをダウンロードします。

| OS | ファイル |
|---|---|
| macOS(Appleシリコン) | `MadakeCAD_<バージョン>_aarch64.dmg` |
| macOS(Intel) | `MadakeCAD_<バージョン>_x64.dmg` |
| Windows 10 / 11(64ビット) | `MadakeCAD_<バージョン>_x64-setup.exe` または `.msi` |
| Linux(x86-64) | `.AppImage`、`.deb`、`.rpm` |

macOSでは、初回の起動を「システム設定」の「プライバシーとセキュリティ」にある「このまま開く」で許可します。

> **お知らせ(2026-12-29):** 最新のリリースv0.5.0は、このページの内容より古いバージョンです。サンプル回路は開けません。このページの機能の一部もありません。次のリリースまでは、[ソースからビルド](#開発)して使用してください。

任意のソフトウェアは次の2つです。

- [ngspice](https://ngspice.sourceforge.io/): シミュレーションと、回路の計算を使う検証に使用します(`brew install ngspice`、`apt install ngspice`)。
- [AIプロバイダ](docs/09-ai-assistant.ja.md#プロバイダ)のうち1つ: AIアシスタントに使用します。Ollamaでは、AIがPCの中で動作します。ほかのプロバイダでは、図面の内容を、選択したプロバイダに送信します。

## クイックスタート

1. MadakeCADを起動し、［ホーム］＞［開く］をクリックします。
2. このリポジトリの[`manual/samples/05-forward-reverse.mdkproj`](manual/samples/05-forward-reverse.mdkproj)を開きます。
3. ［回路図］＞［検証］をクリックします。エラー0件、警告1件(電源の使わないN端子)と、未評価の項目が表示されます。
4. ［回路図］＞［シミュレーション］をクリックすると、回路を計算します。ngspiceが必要です。

アプリの起動中は、同じ操作をターミナルからも実行できます。[`madake`コマンド](docs/10-automation-api.ja.md#madake-cli)はインストーラーに含まれています。macOSとWindowsでは、PATHに含まれません([コマンドの場所](manual/how-to/automation/cli.md))。ソースから使う場合は、`src-tauri`で`cargo install --path crates/madake-cli`を実行します。

```bash
madake open manual/samples/05-forward-reverse.mdkproj
madake verify
madake sim --operate PB2          # 正転のボタンを操作した状態
madake export pdf-book drawings.pdf
```

[`manual/samples/`](manual/samples/)のサンプル回路は10件です。押しボタンと表示灯の回路から、コンベヤ制御盤まであります。取扱説明書の[はじめての操作](manual/tutorials/index.md)で、作成の手順を説明しています。

## ドキュメント

- **[取扱説明書](manual/index.md)**: インストール、はじめての操作、操作手順、リファレンスです。HTMLは[`tools/manual`](tools/manual/README.md)で作成します。
- **解説**: 読む順に番号を付けています。英語版(`*.md`)が正本です。

| # | 文書 | 内容 |
|---|---|---|
| 01 | [概要](docs/01-overview.ja.md) | MadakeCADの目的と設計目標 |
| 02 | [はじめに](docs/02-getting-started.ja.md) | ビルド、起動、トラブルシューティング |
| 03 | [回路図エディタ](docs/03-schematic-editor.ja.md) | 作図、シンボル、シート、シンボルエディタ、盤レイアウト |
| 04 | [規格と出力](docs/04-standards-output.ja.md) | JIS図枠、PDF、SVG、帳票 |
| 05 | [電線管理](docs/05-wire-management.ja.md) | 線色、線径、品番、ハーネス、端子台チャート |
| 06 | [検証とシミュレーション](docs/06-verification-simulation.ja.md) | 検証、直流と交流の計算、制限 |
| 07 | [部品データベース](docs/07-parts-database.ja.md) | 部品マスタ、定格、購入先 |
| 08 | [読み込みと書き出し](docs/08-import-export.ja.md) | KiCad、DXF、ファイル形式 |
| 09 | [AIアシスタント](docs/09-ai-assistant.ja.md) | チャット、プロバイダ、編集の取り消し、整理 |
| 10 | [自動化とAPI](docs/10-automation-api.ja.md) | MCP、REST API、CLI |
| 11 | [機械CAD連携](docs/11-mechanical-integration.ja.md) | FreeCADアドオン「MadakeCAD Link」 |
| 12 | [ロードマップ](docs/12-roadmap.ja.md) | 実装済みの機能と予定 |
| 13 | [詳細仕様書](docs/13-specification.ja.md) | テストから生成した仕様 |

開発者向けの文書(システム設計、データ設計、機能仕様、デザインシステム)は[`docs/internal/`](docs/internal/README.md)にあります。

## 開発

[Rust](https://rustup.rs)、Node.js 20以降、[OSごとのビルドツール](docs/02-getting-started.ja.md#1-必要ソフトウェア)が必要です。

```bash
git clone https://github.com/kousuke-takeuchi/MadakeCAD.git
cd MadakeCAD
npm install
npm run tauri dev        # ビルドしてアプリを起動
scripts/check-all.sh     # プルリクエストの前にすべての検査を実行
```

Tauri 2、Vue 3、Rustで作成しています。画面、AI、CLI、APIのどこから編集しても、1つのエンジンがコマンドとして実行します([システム設計](docs/internal/architecture.md))。

## 貢献

はじめに[CONTRIBUTING.ja.md](CONTRIBUTING.ja.md)をお読みください。[画面の翻訳](CONTRIBUTING.ja.md#画面の翻訳)は、最初の貢献に適しています。プロジェクトのすべての場で[行動規範](CODE_OF_CONDUCT.md)を適用します。脆弱性は[SECURITY.md](SECURITY.md)の手順で報告してください。

## ライセンス

[Apache License 2.0](LICENSE-APACHE)と[MITライセンス](LICENSE-MIT)のどちらかを選択できます。貢献も、追加の条件なしに同じデュアルライセンスです。依存ライブラリのライセンスは[third-party-licenses.md](docs/internal/third-party-licenses.md)にあります。

AutoCAD、AutoCAD Electrical、AutodeskはAutodesk, Inc.の商標です。EPLANはEPLAN GmbH & Co. KGの商標です。KiCadはKiCadプロジェクトの商標です。その他の会社名、製品名は、各社の商標または登録商標です。MadakeCADは、これらの企業やプロジェクトと提携しておらず、承認を受けた製品でも派生した製品でもありません。名称は、MadakeCADが従う慣習と、データを交換するソフトウェアを説明するために使用しています。このリポジトリには、これらの製品の図版、アイコン、画面写真、文章は含まれていません。
