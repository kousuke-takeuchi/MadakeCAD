# MadakeCAD

産業用電気図面CAD(Tauri 2 + Vue 3 + Rust)。JIS準拠の電気配線図の作成、配線検証・回路シミュレーション、AIによる自動作図を目標とする。

## テスト=詳細仕様設計書ルール(2026-08-21決定・必須)

**テストは詳細仕様設計書そのもの**として書く。`docs/13-specification(.ja).md`は`scripts/gen_spec.py`がテストから自動生成する(手編集禁止)。

- **全テストに仕様文を必ず付ける**:
  - Rust: `#[test]`/`#[tokio::test]`の直前に`///`を2行(1行目=英語、2行目=日本語)。初心者ユーザーが読んで挙動が分かる文にする(実装用語の羅列ではなく「何がどうなる」を書く)
  - Vitest: `it("英語の仕様文")`+直前の行に`// ja: 日本語の仕様文`
  - Python(FreeCADアドオン): `def test_…`直後のdocstringを2行(1行目=英語、2行目=日本語)
- **機能追加・変更時はテストを網羅的に書く**(正常系・境界・エラー系)。テストが無い挙動は仕様に存在しないものとして扱う
- テストを追加・変更したら`python3 scripts/gen_spec.py`で仕様書を再生成してコミットに含める(CIの`--check`で鮮度を強制)
- 仕様文が書けないテストは設計を疑うサイン(1テスト=1挙動に分割する)

## ドキュメント言語ルール(2026-08-21決定)

- **英語を正本**とする: `README.md`は英語、日本語版は`README.ja.md`のように同名+`.ja.md`
- 新規ドキュメントは英語+日本語版をセットで作成し、内容を同期させる
- **公開用**は`docs/`直下に読み順の連番(`01-overview.md`〜`12-roadmap.md`、目次=README.md)。**内部資料**(開発用)は`docs/internal/`
- 既存の日本語のみの内部資料は段階的に英語正本へ移行する(移行までは日本語版が正)

## 取扱説明書ルール(2026-12-25決定・必須)

MadakeCADは、利用者向けの取扱説明書と手動テストケースを常に網羅した状態で持つ。

- **機能を追加・変更したコミットに、その説明のページ(`manual/`)と手動テストケース(`tests/manual_cases/TC-<領域>-<番号>.md`)を含める**。画面の文言(`src/locales/ja.json`)を変えたら、説明書とテストケースの引用も同じコミットで直す
- 説明書は日本語を原文とし、同じコミットで英語版も更新する(訳は`manual/locales/en/`、画像は`manual/_images/en/`。`tools/manual/translate.py --check`が訳の抜けを検出する。手動テストケースは日本語だけ。上の「英語を正本」の規則は`docs/`のもので、説明書には適用しない)。文章はmanual-kitの`ja-help-writing`、ページの組み立ては`user-manual`に従う
- 画面のない機能、押しても動かないボタンを、動くものとして書かない。確認できなかった事実は「未確認」と書く
- ビルドと検査: `manual/.venv/bin/python tools/manual/build.py`(警告は失敗。`scripts/check-all.sh`が`manual/.venv`のあるときに実行する)。環境の作り方、書き方、画面写真の予定は`tools/manual/README.md`
- `tools/manual/`のツールとそのテストはmanual-kitから取り込んだもので、「テスト=詳細仕様設計書ルール」(仕様文、`gen_spec.py`)の対象外

## 必読ドキュメント

- 内部資料の索引: `docs/internal/README.md`
- 要件定義書: `docs/internal/requirements.md`(ビジョンG1-G5・マイルストーンM1-M6)
- 機能仕様集(未実装機能M2〜M6の仕様): `docs/internal/specs/`(進行方針: 仕様→全体デザイン→計画→実装)
- 全体設計(スペック): `docs/superpowers/specs/2026-08-20-madakecad-design.md`(設計判断の記録)
- システム設計(構成図・ファイルマップ・状態遷移・変更レシピ): `docs/internal/architecture.md`
- 技術スタック: `docs/internal/tech-stack.md` / データ設計: `docs/internal/data-model.md`
- 機能インベントリ(実装済み・未実装の棚卸し): `docs/internal/feature-inventory.md`
- 公開用ドキュメント(連番): `docs/01-overview.md`〜`12-roadmap.md`(環境構築=02)
- 実装計画: `docs/superpowers/plans/` 配下(日付順)
- 開発方針の原点と参考図面: `docs/references/README.md`(社外秘情報を含むためREADMEごとgit管理外。各自ローカルに保持)

## アーキテクチャの絶対原則

**ドキュメントへの全ての編集は madake-core の `Command` として `Engine::execute()` を通すこと。**
モデル(`Project`/`Sheet`/`Entity`)を直接書き換えるコードを追加してはならない。UI(Tauri IPC)、MCPサーバー、将来のヘッドレス実行は全て同じCommand APIを共有し、undo/redo履歴とpatch配信(`doc:patch`イベント)が一元化されている。新しい編集操作が必要な場合は`Command` enumに追加し、`apply()`で逆コマンドを返すこと。

```
UI操作/MCPツール → Command(JSON) → Engine(madake-core) → Patch(JSON) → broadcast → UI/クライアント反映
```

## 構成

- `src-tauri/crates/madake-base` — ドキュメントモデル、Commandエンジン(undo/redo)、JISシンボルライブラリ、ファイルIO。UI非依存。ロジックは原則ここか次の3つに置く
- `src-tauri/crates/madake-layout`(並べ直し・引き直し・下書き)、`madake-interop`(DXF・KiCad)、`madake-output`(PDF・PNG・帳票シート) — baseだけに依存する(dev-dependencyも同じ。`scripts/check_layers.py`が確かめる)
- `src-tauri/crates/madake-core` — 上の4つを再公開する窓口。利用側は`madake_core::…`のまま使う。複数の層を使う`demo_seed`の例とテストだけを持つ
- `src-tauri/crates/madake-mcp` — 内蔵MCPサーバー(rmcp 3.x / Streamable HTTP、127.0.0.1:9310/mcp)。`SharedDoc`がUIとMCP共通の編集入口
- `src-tauri/crates/madake-cli` — `madake` コマンド(bin名`madake`)。Link APIを叩くだけの薄いクライアントで、ロジックは持たない
- `src-tauri/src` — Tauri本体(IPCハンドラ、MCP起動、patchのwebview転送)
- `src/` — Vue 3 + TypeScript + Pinia。図面キャンバスはCanvas2D自作レンダラ(SVG/WebGL不使用)
- `freecad-addon/` — FreeCADアドオンWB「MadakeCAD Link」(Python)。`madakecad_link/`のclient/model/events/settingsはFreeCAD非依存で単体テスト、panel/commandsだけがFreeCAD/Qt依存。書き込みはLink APIの`/commands`経由のみ

## コマンド

```bash
npm run tauri dev                 # アプリ起動(vite + cargo)
cd src-tauri && cargo test        # Rustテスト(コアはここに集中)
npx vue-tsc --noEmit              # フロント型チェック
python3 -m unittest discover -s freecad-addon/tests   # FreeCADアドオン(純Python部分)のテスト
manual/.venv/bin/python tools/manual/build.py   # 取扱説明書とテスト実施画面のビルド(manual/dist/。準備はtools/manual/README.md)
scripts/check-all.sh              # 全検査を並列に実行して1つの表で結果を出す(ブランチごとにpush前に1回。開発中は対象を絞ったテストだけ)
```

ターミナルから起動中のアプリを操作する`madake` CLI(廃止したコマンドラインUIの代替):

```bash
cargo run -p madake-cli -- status                    # 接続確認+概要 (cargo install --path crates/madake-cli で madake として常用)
cargo run -p madake-cli -- netlist [--sheet <ID>]
cargo run -p madake-cli -- verify [--sheet <ID>]     # 図面検証 (ERC+電気検証)
cargo run -p madake-cli -- potentials                # ネットの電位の一覧 (種類・相・電圧・供給元と、食い違い)
cargo run -p madake-cli -- potential-set <シートID> <ラベルID> --kind dc --volts 24 --pole plus  # ネットラベルか電源の印に電位を指定 (--clear で解除。undo可)
cargo run -p madake-cli -- parts [<検索語>] [--category <c>]  # 部品DB検索
cargo run -p madake-cli -- sim [--open SW1,K1] [--operate K1] [--set M1.current_a=40] [--short P24] [--case NAME]  # DC動作点シミュレーション (属性の置き換え・地絡・計算ケース・定格超過)
cargo run -p madake-cli -- reroute [--sheet <ID>] [--net <NAME>]...  # 配線の自動の引き直し (接続は変えない。undo一発)
cargo run -p madake-cli -- arrange [--sheet <ID>] [--channel MM]  # 部品の並べ直し (並び順を保って整列し、通り道をあけて全配線を引き直す。undo一発)
cargo run -p madake-cli -- draft <request.json>      # 機能シートの下書き (元の図の .mdkproj から1シート足す。依頼JSONに source_path。undo一発)
cargo run -p madake-cli -- draft-check <source.mdkproj> [--ignore REF]...  # 下書きしたシート全部が元の図と同じつながりかの検算 (合わなければ終了コード1)
cargo run -p madake-cli -- renumber [--sheet <ID>] [--mode append|renumber] [--start N]  # 線番の自動採番
cargo run -p madake-cli -- terminals [--sheet <ID>]  # 端子台一覧 (参照記号・極数・ジャンパ・entity id)
cargo run -p madake-cli -- export svg|pdf|dxf|kicad <path> [--sheet <ID>]   # dxf=ACADE/EPLAN向け、kicad=.kicad_sch
cargo run -p madake-cli -- export bom|wire-list|terminal-chart|terminal-diagram|xref-table <path> [--format csv|pdf] [--terminal <参照記号|ID>]  # 帳票5種 (形式は既定で拡張子判定)
cargo run -p madake-cli -- export pdf-book <path> [--reports wire-list,terminal-chart,terminal-diagram,bom,xref] [--no-cover]  # 表紙+全シート+帳票を1PDFへ
cargo run -p madake-cli -- save|open <path.mdkproj>   # open は .kicad_sch / .dxf も可 (--wire-layer で配線レイヤ指定)
cargo run -p madake-cli -- exec <commands.json>      # Command配列JSON → POST /api/v1/commands
cargo run -p madake-cli -- undo|redo
```

共通オプション`--port`(既定9310)/`--json`(生JSON)。使い方の詳細は`README.md`。

Rustは`~/.cargo/bin`にある(rustup)。PATHに無ければ `export PATH="$HOME/.cargo/bin:$PATH"`。

## 座標系・単位

- 用紙座標系: mm単位、左上原点、Y下向き。全エンティティ座標はこれ
- グリッド/ピンピッチ: 2.5mm。シンボル定義のピンは必ず2.5mmグリッド上
- 回転は0/90/180/270のみ

## ドメイン用語(参照図面の慣習)

- 線径は「sq」(mm2断面積: 0.3sq, 0.75sq, 3.5sq等)、線色+sqから電線品番を引く(`Project::wire_parts`)
- 図枠=JIS(表題欄・改訂欄・ゾーン番号)。目標品質はユーザー提供の参考図面(社外秘、`docs/references/README.md`参照)
- シンボルはJIS C 0617系。参照記号接頭辞: R/F/C/D/SW/PB/K(リレー)/J(コネクタ)等

## デザインシステム

`design/opendesign/DESIGN.md`(規則)と`design/opendesign/tokens.css`(値)が共通デザインルールの正。部品ごとの詳しい寸法と実装済み画面の仕様は`docs/internal/design-system.md`。実装の色定義は`src/App.vue`のCSS変数と`src/canvas/theme.ts`のみ(`tokens.css`と同じ値に保つ)。コンポーネントへの生色コード直書き禁止。

**デザイン作業の手順(必須)**: 新しい画面・UIをデザインするときは、
1. まず`design/opendesign/DESIGN.md`・`components.html`・`docs/internal/design-system.md`を参照し、既存のトークン・コンポーネントを再利用する
2. 足りないコンポーネントがあれば、**先に`components.html`・`app.css`・`DESIGN.md`へ追加**(命名・状態バリエーション含む)してから画面で使用する
3. 追加したコンポーネントは`docs/internal/design-system.md`にも同時に記載する(両者は常に同期)
4. **動作しない操作は画面に出さない**。隠した操作は`docs/internal/feature-inventory.md`の一覧に書き、実装した時点で戻す

## UIデザインワークフロー

UIはOpenDesign(open-design MCP、プロジェクトid `madakecad`)で先にデザインし、利用者の承認後に実装する(2026-12-25決定。それまでのPencilから移行)。デザインファイルは`design/opendesign/`(画面は`screens/`、一覧は`index.html`)で、OpenDesignのプロジェクトフォルダとの同期方法は`DESIGN.md`の「同期」。デザイン前に同分野の製品(AutoCAD Electrical / EPLAN / ACAD-DENKI など)の公式ヘルプを調べ、出典を`docs/internal/research/`に残す。UIの見た目に関わる実装はデザイン確定前に進めないこと。

Pencilのデザインファイル(`*.pen`)は2026-12-27にリポジトリから削除した。コミットしない(`.gitignore`で除外)。

## FreeCAD連携(将来フェーズM、設計済み)

内蔵HTTPサーバーにLink API(`/api/v1`、素のJSON REST)を追加し、FreeCADアドオンWB「MadakeCAD Link」から部品対応付け・3D配線ルーティング・電線長の書き戻しを行う(spec §7)。**Link API経由の書き込みも必ずCommandエンジンを通すこと。** entity UUIDが対応付けのキーで、FreeCAD側は`madake_id`カスタムプロパティ、MadakeCAD側は`Project.mech_links`に保存する。電気データはMadakeCAD、ジオメトリ(配置・経路長)はFreeCADがマスタ。

## 開発プロセス

superpowersプラグインの方法論に従う: brainstorming→spec、writing-plans→plan、TDD(red/green)、タスクごとに小さくコミット。仕様変更時はspec/planを先に更新する。

## 注意

- `.mdkproj`は整形JSON。フォーマット変更時は`format_version`を上げてマイグレーションを書く
- rmcp/Tauri等のAPIはバージョン差が大きい。推測せずローカルの`~/.cargo/registry/src`かdocs.rsで確認
- アプリ起動中はMCP(/mcp)とLink API(/api/v1、REST+SSE)がポート9310で生きている。テストで同時起動する場合は`MADAKE_MCP_PORT`で回避
- **UIの実機検証**: `npm run tauri dev`起動中に http://localhost:1420 をブラウザ(Playwright/Browserツール)で開くと、フロントがLink API経由で実バックエンドに接続される。スクリーンショット確認・クリック操作テストはこの経路で行う(ネイティブウィンドウのキャプチャは不要)
