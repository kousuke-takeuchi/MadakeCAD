<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/lockup-dark.png">
  <img src="docs/images/lockup-light.png" alt="MadakeCAD" width="300">
</picture>

**AI-firstな産業設備向け電気CAD — JIS / IEC / ISO 準拠を目指して**

ロボット・機械・制御盤の規格準拠配線図を作図 —
AIアシスタントは人間と同じundo可能なコマンドエンジンで編集し、
検証は実回路ソルバ(ngspice)の解に基づく。

[![CI](https://github.com/kousuke-takeuchi/MadakeCAD/actions/workflows/ci.yml/badge.svg)](https://github.com/kousuke-takeuchi/MadakeCAD/actions/workflows/ci.yml)
[![仕様項目](https://img.shields.io/badge/spec_clauses-1737_tested-blue)](docs/13-specification.ja.md)
![Status](https://img.shields.io/badge/status-alpha-orange)
![Platform](https://img.shields.io/badge/platform-macOS_%7C_Windows_%7C_Linux-lightgrey)
![Built with](https://img.shields.io/badge/built_with-Tauri_2_·_Vue_3_·_Rust-24C8DB)
![Docs](https://img.shields.io/badge/docs-EN_%7C_JA-informational)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](#ライセンス)

[概要](docs/01-overview.ja.md) · [はじめに](docs/02-getting-started.ja.md) · [ドキュメント](#ドキュメント) · [詳細仕様](docs/13-specification.ja.md) · [ロードマップ](docs/12-roadmap.ja.md) · [English](README.md)

<img src="docs/images/sample-drawing.svg" alt="サンプル図面: JIS A3図枠の48V電源・制御系統図" width="820">

*MadakeCADで出力した図面: ゾーン番号・表題欄付きJIS A3図枠、改訂欄、ネット単位の線番、ハーネス境界(破線囲み)、ネットラベル脇のシート間クロスリファレンス*

</div>

---

## なぜMadakeCADか

- 🏭 **基板CADは設備配線に不向き** — 規格図枠(JIS/ISO)・電線品番管理・端子台中心の結線・電線リストが無い
- 💰 **産業用CAD(AutoCAD Electrical・EPLAN)はクローズドで重い** — AI統合も無い
- 🤝 **熟練が入場券であってはならない** — LLMを介せば非熟練者も正しい図面を作れ、ベテランは速い慣習的CAD操作をそのまま使える

## 特徴

- ✏️ **専用回路図エディタ** — JIS C 0617 / IEC 60617系の同梱47種+ピン数可変の端子台/コネクタ/PLCモジュール、直交配線+グリッド/ピンスナップ、参照記号自動採番、複数シート、レイヤ、値セット付きの回路マクロ、コイル⇔接点クロスリファレンス、ラダーページを生成できるPLC I/O割付表、デバイスナビゲータ付きのプロジェクト内検索
- 🧩 **自分で記号を描ける** — 2.5mmグリッドのシンボルエディタ(属性スロット・接続点・自動導出の回転バリアント・保存前チェック)。同梱シンボルの複製から始めれば、そのままユーザーライブラリに入って配置できる
- 🗜️ **2D盤レイアウト** — 盤枠・DINレール・ダクトを持つ盤シート、部品DBの寸法で作るフットプリント、未配置部品一覧からのクリック配置+レールスナップ、BOMと一致するバルーンのアイテム番号、重なり/レール外/充填率の検査
- 📐 **規格に忠実な出力** — 現状はJIS図枠(ゾーン・表題欄)を差し替え可能なJSON図枠テンプレート+プロパティバインドで描画、IEC 60617 / IEC 81346 / ISO 7200系はロードマップ。日本語フォント埋め込みの印刷品質SVG/PDF、帳票(From-Toワイヤリスト・端子台チャート・端子接続図・部品表・ケーブル一覧・クロスリファレンス表・PLC I/Oレポート・盤内部品配置表・盤内配線図・ハーネス表・マークチューブデータ・電線切断リスト)をCSV/図枠付き図面シート/回路図と綴じた1つのPDFで出力
- ✅ **ソルバ裏付けの検証** — ERC+電気チェック(到達性・許容電流・電圧降下・ヒューズ定格)をngspiceのDC解で判定
- ⚡ **DCシミュレーション** — ネット電圧・部品電流/電力、スイッチ開閉のwhat-if
- 🗄️ **部品データベース** — 定格・購入先リンク付きローカルSQLiteマスタ+電線品番マスタ。配置で定格が自動設定
- 🤖 **AIアシスタント内蔵** — チャットがMCP経由で作図・編集。JIS/IECの作図慣習を内蔵し、ERC検証 → 修正 → 再検証を自走してから報告する。AIのターンは全てundo可能で、手編集を巻き込まない。ワンクリックの整えループ、複数会話の並列作業、プロバイダ6経路の選択(Claude Code CLI / Anthropic API / GitHub Copilot CLI / OpenAI互換API / ローカルOllama(キー不要・PCの外へ出ない)/ Google Gemini)にも対応
- 🔌 **全部自動化できる** — MCPサーバー・REST API+SSE・`madake` CLIが同じコマンドエンジンを駆動

## クイックスタート

前提: [Rust](https://rustup.rs)、Node.js 20+。任意: [ngspice](https://ngspice.sourceforge.io/)(回路解析検証)、AIチャット用に6経路の**どれか1つ**([Claude Code](https://claude.com/claude-code)=既定 / Anthropic APIキー / GitHub Copilot CLI / OpenAI互換エンドポイント / ローカルの[Ollama](https://ollama.com) / Geminiキー)。APIキーはOSキーチェーンに保存する。詳細は[AIアシスタント > プロバイダ](docs/09-ai-assistant.ja.md#プロバイダ)。

```bash
git clone <このリポジトリ>
cd MadakeCAD
npm install
npm run tauri dev
```

詳細な手順・任意コンポーネント・トラブルシューティング: **[はじめに](docs/02-getting-started.ja.md)**

## ドキュメント

読み順に連番が振ってあります:

| # | ドキュメント | 内容 |
|---|---|---|
| 01 | [概要](docs/01-overview.ja.md) | MadakeCADとは・存在理由・設計目標 |
| 02 | [はじめに](docs/02-getting-started.ja.md) | インストール・ビルド・起動・トラブル対処 |
| 03 | [回路図エディタ](docs/03-schematic-editor.ja.md) | キャンバス・ツール・シンボル・シート・レイヤ・シンボルエディタ・盤レイアウト |
| 04 | [規格・出力](docs/04-standards-output.ja.md) | JIS図枠・PDF/SVG・帳票・PDF一括出力 |
| 05 | [電線管理](docs/05-wire-management.ja.md) | 線色・線径・品番・ハーネス・端子台チャート |
| 06 | [検証・シミュレーション](docs/06-verification-simulation.ja.md) | ERC・電気チェック・DC解析 |
| 07 | [部品データベース](docs/07-parts-database.ja.md) | 部品マスタ・定格・購入先 |
| 08 | [インポート/エクスポート](docs/08-import-export.ja.md) | KiCad入出力・AutoCAD Electrical / EPLANとのDXF連携・ファイル形式 |
| 09 | [AIアシスタント](docs/09-ai-assistant.ja.md) | チャット作図・規格知識・検証ループ・テンプレート・ターン巻き戻し・整えループ・並列会話・プロバイダ設定 |
| 10 | [自動化・API](docs/10-automation-api.ja.md) | MCPツール・REST API・CLI |
| 11 | [機械CAD連携](docs/11-mechanical-integration.ja.md) | FreeCADアドオン「MadakeCAD Link」(ネットリストビュー・ライブ追従)と連携ロードマップ |
| 12 | [ロードマップ](docs/12-roadmap.ja.md) | マイルストーンM1〜M6 |
| 13 | [詳細仕様設計書](docs/13-specification.ja.md) | **テストスイートから自動生成** — 全項目が機械検証済み |

各ページは英語が正本(`.md`)で日本語版(`.ja.md`)を併設。開発者向け内部資料(アーキテクチャ・データモデル・機能仕様・デザインシステム)は[`docs/internal/`](docs/internal/README.md)。

## アーキテクチャ(一行で)

```
UI · AIチャット · CLI · REST  →  Command(JSON)  →  エンジン(Rust)  →  patch  →  全クライアントへ即時反映
```

どの入口の編集も単一エンジンへのundo可能なコマンド — これがAI編集を安全にする仕組み。詳細: [internal/architecture.md](docs/internal/architecture.md)

## ステータスとロードマップ

**アルファ版。** マイルストーンM1(基盤)・M2(産業図面の完全再現: 改訂欄・線番・ハーネス境界・シート間クロスリファレンス)・M3(AIファースト作図: 規格知識・自己検証ループ・安全なターン巻き戻し・開始テンプレート・整えパスとバリアント・並列会話・プロバイダ6経路)・**M4(産業CAD中核)**・M5(FreeCAD連携)・M6の公開準備(3OSのCIと配布物、UI 6言語 — 英語と日本語は完備、中国語/スペイン語/フランス語/ドイツ語は一部、コントリビュータ向け文書)が完了。M4はフェーズ4段階 — 端子台チャートと帳票拡充/回路マクロ・コイル⇔接点クロスリファレンス・検索とナビゲーション/シンボルライブラリ拡充・マクロ値セット・PLC I/O/そして図枠テンプレート・シンボルエディタ・2D盤レイアウト。[ロードマップ](docs/12-roadmap.ja.md)参照。Tauri 2 + Vue 3 + Rust製。

## コントリビュート

docs-first・design-first(Pencil)・TDDのワークフロー。まず[CONTRIBUTING.ja.md](CONTRIBUTING.ja.md)、次に[`docs/internal/`](docs/internal/README.md)へ(アーキテクチャ・変更レシピ・機能仕様が揃っています)。[行動規範](CODE_OF_CONDUCT.md)は全てのプロジェクト空間に適用され、脆弱性の報告方法は[SECURITY.md](SECURITY.md)にあります。UI翻訳は`src/locales/`([i18n仕様の翻訳者向け節](docs/internal/specs/i18n.ja.md#6-翻訳者向け)参照)。**英語と日本語は完備。中国語・スペイン語・フランス語・ドイツ語は約6割まで翻訳済み** — 残りのキーは存在するが値は英語のままなので、その範囲はUIが英語で表示される。ここを埋めるのは最初の貢献に向いている。ドキュメントは英語が正本、日本語版は`*.ja.md`。

## ライセンス

以下のいずれかを選択できます(デュアルライセンス):

- Apache License 2.0([LICENSE-APACHE](LICENSE-APACHE))
- MITライセンス([LICENSE-MIT](LICENSE-MIT))

明示的な表明がない限り、このプロジェクトへ意図的に提出されたコントリビュートは、追加条件なしに上記デュアルライセンスで提供されるものとします。

依存パッケージのライセンス一覧は[third-party-licenses.md](docs/internal/third-party-licenses.md)(`python3 scripts/gen_licenses.py`で再生成)。

### 商標について

AutoCAD・AutoCAD Electrical・AutodeskはAutodesk, Inc.、EPLANはEPLAN GmbH & Co. KG、SOLIDWORKSはDassault Systèmes、KiCadはKiCadプロジェクトの商標です。MadakeCADはこれらといかなる提携・承認関係もなく、これらの派生物でもありません。これらの名称は、MadakeCADが従う産業図面の慣習と、連携対象のツールを説明する目的でのみ言及しています。これらの製品由来の図版・アイコン・スクリーンショット・文言は一切含みません。
