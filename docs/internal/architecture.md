# システム設計書(アーキテクチャ)

作成: 2026-08-21。**ソースコードを修正する人向けの全体像**。データ構造は[データ設計書](data-model.md)、依存の選定理由は[技術スタック](tech-stack.md)。

## 1. システム構成

```mermaid
flowchart TB
    subgraph app["Tauriアプリ (1プロセス)"]
        subgraph webview["WebView (src/ : Vue 3 + TS)"]
            UI[コンポーネント群<br>リボン/キャンバス/パネル]
            Stores[Piniaストア<br>document=patchミラー]
            Controller[EditorController<br>ツール状態機械]
            Renderer[Canvas2Dレンダラ]
        end
        subgraph rust["Rust (src-tauri/)"]
            Tauri[Tauri本体 src-tauri/src<br>IPCハンドラ・patch転送]
            MCP[madake-mcp<br>MCPサーバ+Link API]
            Agent[madake-agent<br>AIチャット会話管理]
            Core[madake-core 窓口<br>base / layout / interop / output]
            Shared[(SharedDoc<br>engine+patches)]
        end
    end
    NG[ngspice<br>サブプロセス]
    CC[claude CLI<br>サブプロセス]
    DB[(parts.sqlite<br>部品DB)]
    EXT[外部クライアント<br>Claude Code / madake CLI /<br>ブラウザ検証 / FreeCAD将来]

    UI --> Controller --> Stores
    Stores -- "ipc.ts (invoke / HTTP)" --> Tauri
    Stores -. "Tauri外はLink APIへ自動フォールバック" .-> MCP
    Tauri --> Shared
    MCP --> Shared
    Agent --> Shared
    Shared --> Core
    Tauri -- "doc:patchイベント" --> Stores
    MCP -- "SSE /api/v1/events" --> EXT
    EXT -- "MCP /mcp・REST /api/v1" --> MCP
    Agent --> CC
    CC -- "MCP自己接続" --> MCP
    Core --> NG
    MCP --> DB
    Tauri --> DB
    Stores --> Renderer
```

**絶対原則**: ドキュメントへの全編集は`Command`として`Engine::execute()`を通す。
入口がUI/AI/CLI/外部APIのどれでも、`SharedDoc`(engine+patch broadcast)に合流するので、undo/redo・リアルタイム反映・rev番号が常に一貫する。

## 2. クレート・依存関係

```
madake-cad (Tauri本体) ──┬──> madake-mcp ──┬──> madake-core   (窓口。ドメインの再公開だけ)
                          │                 └──> madake-agent ──> (claude CLIをspawn)
                          ├──> madake-agent
                          └──> madake-core
madake-core ──┬──> madake-layout  ──┐
              ├──> madake-interop ──┼──> madake-base   (UI非依存。ロジックは原則 base か上の3つ)
              ├──> madake-output  ──┘
              └──> madake-base
madake-cli (独立バイナリ) ──> reqwestでLink APIを叩くだけ(コアに依存しない薄いクライアント)
```

依存は一方向(core←mcp←cad)。coreはTauri/axum/rmcpを知らない。

| クレート | 中身 |
|---|---|
| `madake-base` | 下の3つ以外の全モジュール(モデル・Command・シンボル・ネットリスト・帳票・検証・SVG・部品DB・ファイルIO) |
| `madake-layout` | `arrange`・`draft`(`draft_channel`と下書きのテスト)・`draft_check`・`route` |
| `madake-interop` | `dxf`・`kicad` |
| `madake-output` | `pdf`・`raster`・`report_sheet`・`terminal_diagram`・`panel_wiring`(svg2pdf・pdf-writer・resvgはここだけが使う) |
| `madake-core` | `madake-base`と上の3つを再公開する。利用側は今までどおり`madake_core::draft::…`と書く。複数の層を使う`demo_seed`の例とテストはここ |

層の決まり(`scripts/check_layers.py`が`scripts/check-all.sh`とCIで確かめる):

- `madake-base`はワークスペースのほかのクレートに依存しない。3つのクレートは`madake-base`だけに依存する(dev-dependencyも同じ)
- `madake-base`の中のモデル層(`geometry`・`model`・`device`・`diagnostic`・`shape`・`caption`・`stroke_font`・`harness`・`block_spec`・`plc_options`・`text_color`)は、本番のコードで層の外のモジュールを呼ばない(`#[cfg(test)]`の中は対象外)。モデル層にモジュールを足すときは`scripts/check_layers.py`の`MODEL_LAYER`にも足す
- 3つのクレートが使う`madake-base`の非公開部分は`#[doc(hidden)] pub`にする
- 上のクレートのテストが使う`madake-base`のテスト用の関数は、feature `test-support` で公開する(dev-dependencyだけが有効にする)
- 複数の層が要るテストは、いちばん上のクレートに置く
- baseのモジュールから下の3クレートのモジュールは呼べない。共有する小さな関数はbaseに置く(例: `natural.rs`の`natural_cmp`)

## 3. フォルダ・ファイルマップ

### Rust: ドメインの心臓部(`src-tauri/crates/madake-base`と、下の表で場所を書いたクレート)

| ファイル | 責務 |
|---|---|
| `model.rs` | Project/Sheet/Entity(Symbol・Wire・Junction・NetLabel・Text)、表題欄・改訂欄 |
| `command.rs` | `Command` enum(全編集操作)+`Engine`(execute/undo/redo、Patch生成、revision) |
| `history.rs` | undo履歴の件数の上限、捨てた段を含む深さ、図面に残っている編集の数え方 |
| `rollback.rs` | 図面の写しを取らずに逆コマンドで戻せるコマンドの一覧 |
| `geometry.rs` | Point(mm)、グリッドピッチ、回転/ミラー(`rotate_local`・`transform_local`・`rotate_arc_angles`)、文字幅の見積り(`text_width`) |
| `device.rs` | 機器表の型(`Device`/`DeviceTag`/`TagStyle`)と、機器表を持つ形式の版番号`DEVICE_TABLE_FORMAT` |
| `device_table.rs` | 機器表を保つ処理: 移行・読み込みの直し(`normalize`)・編集のあとの付け替え(`reconcile`)・フットプリントとPLC割付の指し先(`sync_links`)・索引(`device_index`) |
| `device_function.rs` | 機能への割り当て(`assign`)と端子番号の決定(`pin_labels`)。端子の表記は`conn::PinLabels`がここを引き、帳票・配線表・DXF・KiCad・ピン指定・検証が同じ番号を使う。画面の写しは`src/canvas/deviceTerminals.ts` |
| `diagnostic.rs` | 指摘の型`Diagnostic`/`Severity`(`verify`が再公開) |
| `block_spec.rs` | ブロックの保存される仕様(属性のキー・ピン表とコネクタの種類の型・読み取りと検査。`block`と`connector`が再公開) |
| `plc_options.rs` | PLC I/O図面の生成設定(`PlcSheetOptions`)と属性キー(`plc`が再公開) |
| `text_color.rs` | 文字と図形の色トークン(`text_style`が再公開) |
| `symbol.rs` | 静的シンボル13種+動的生成(`connector_{n}p`/`terminal_block_{n}p`)、`resolve_symbol`/`sheet_symbol_defs` |
| `netlist.rs` | 接続を決める唯一の場所: シートのネット(座標一致・Junction・ラベル・端子台貫通・渡り・区間ケーブルの芯)、プロジェクト全体のネット(`extract_netlist_project`。同じ名前のラベルでシートを結び、シートのネットリストはその1シートぶん) |
| `connection.rs` | 接続の表(From-To): 図面から導く端子から端子への接続。電線リスト・端子台チャート・PLC I/Oレポート・盤内配線図はこれだけを読む(帳票ごとの端の調べ方は持たない)。端子の名前を決めるのは`terminal_key`だけ |
| `verify.rs` | ERC+電気検証→`Diagnostic`。ngspice実解優先、近似フォールバック |
| `spice.rs` | 図面→SPICEデッキ(接続点ノード・ワイヤ=抵抗・分割按分・開路what-if) |
| `ngspice.rs` | ngspice探索(env→PATH→OS既定)+`-b`実行+出力パース |
| `sim.rs` | DC動作点のユーザー向け結果(`SimOpResult`) |
| `svg.rs` | JIS図枠+全エンティティのSVG出力(印刷品質の正) |
| `transform.rs` | 部品の移動・回転・反転と、つながった配線の追従の計画(`TransformEntities`)。画面側`tools/connectedTransform.ts`と同じ手順 |
| `wire_lanes.rs` | 追従する配線に、別のネットの線・ピンに重ならない通り道を割り当てる規則。画面側`tools/wireLanes.ts`と同じ手順で、`madake-core`の`tests/fixtures/wire_follow_cases.json`を両方のテストが読む |
| `label_place.rs` | 配線に横切られる文字(参照記号・型番・機能ラベル、線番、配線注記)の移し先。SVG・PDF・DXF・KiCadが共用 |
| `pdf.rs`(`madake-output`) | SVG→PDF変換(svg2pdf、フォント埋め込み) |
| `reports.rs` | BOM CSV・電線リストCSV |
| `parts.rs` | 部品DB(SQLite、schema_version管理+マイグレーション) |
| `kicad.rs`(`madake-interop`) | S式パーサ+`.kicad_sch`→Project変換(`ImportReport`) |
| `io.rs` | `.mdkproj`の保存/読込 |

### Rust: その他クレート

| 場所 | 責務 |
|---|---|
| `madake-mcp/lib.rs` | `SharedDoc`(engine+patch broadcast)、MCPツール定義(rmcp)、`serve()`(9310で/mcpと/api/v1を同居) |
| `madake-base/derived.rs` | 同じ図面の写しから作る途中の表(接続の表・全シートのネットリスト)の使い回し |
| `madake-mcp/derived.rs` | 図面の写し(`SharedDoc::snapshot`)と、版番号ごとの計算結果の覚え(5.5) |
| `madake-mcp/operations.rs` | 画面・Link API・MCP・エージェントが共通で使う重い読み取り(検証・シミュレーション・ネットリスト・帳票・書き出し) |
| `madake-mcp/session.rs` | 図面のファイル状態(保存先・保存した内容のハッシュ・図面のid)。図面の置き換え(`replace_document`)と保存(`save_file`)の唯一の入口、`doc:file`の通知元 |
| `madake-mcp/link_api.rs` | Link API(REST+SSE)。CORS/オリジンとHostのガード(`/mcp`にも掛ける)。全書き込みはSharedDoc経由 |
| `madake-mcp/agent.rs` | SharedDoc⇔madake-agentのブリッジ、保存/読込/KiCadインポート(チャット履歴込み) |
| `madake-agent/backend.rs` | `AgentBackend`トレイト+ClaudeCodeCliBackend(claude -p、stream-jsonパース) |
| `madake-agent/manager.rs` | 会話マネージャ(ターン実行・キャンセル・ターンの巻き戻し) |
| `madake-agent/conversation.rs` `events.rs` `settings.rs` | 会話モデル・イベント配信・AI設定 |
| `madake-cli/` | `madake`コマンド。`cli.rs`=引数/ディスパッチ、`client.rs`=HTTP、`format.rs`=人間向け整形 |
| `src-tauri/src/lib.rs` | Tauri IPCハンドラ(#[tauri::command]群)、MCPサーバ起動、patch→`doc:patch`転送、ファイル状態→`doc:file`転送、部品DB起動時オープン |

### フロント: `src/`

| 場所 | 責務 |
|---|---|
| `ipc.ts` | 通信の一枚岩。型定義(Command/Patch/Entity/Diagnostic…)+`Ipc`インタフェース。**Tauri内=invoke、ブラウザ=Link API**の2実装を自動切替 |
| `stores/document.ts` | **patchミラー**(唯一の真実はRust側。patchだけ適用、直接変更禁止)。選択・アクティブシート |
| `stores/ui.ts` | UI状態(ダイアログ開閉・左パネルタブ・表示クラス・ログ) |
| `stores/verification.ts` `simulation.ts` `parts.ts` `chat.ts` `settings.ts` | 各機能の取得結果・パネル状態 |
| `stores/revisions.ts` `wireNumbers.ts` | 改訂欄編集・線番自動採番ダイアログの下書き状態(確定時にCommandを1回実行) |
| `tools/controller.ts` | **ツール状態機械**(select/wire/place)。ポインタ/キー入力→ローカルプレビュー→確定時にCommand発行。reveal(選択+ズーム) |
| `canvas/renderer.ts` | 純関数レンダラ(グリッド・図枠・エンティティ・選択・表示クラスフィルタ) |
| `canvas/viewport.ts` | mm⇔px変換・ズーム・スナップ |
| `canvas/dynamicSymbol.ts` | 動的シンボルのTS版生成(Rustと座標一致、テストで突き合わせ) |
| `canvas/viewClasses.ts` | 表示クラス(レイヤ)定義 |
| `canvas/wireNumbers.ts` | 線番のまとまりと、いつもの位置の計算(svg.rsと同一ルール) |
| `canvas/labelPlacement.ts` | `label_place.rs`と同じ規則の画面側。見本`label_place_cases.json`を両側のテストで共用 |
| `canvas/agentOverlay.ts` `theme.ts` | AI編集領域パルス・色トークン |
| `components/` | 画面部品(EditorLayoutが全体、CanvasViewが描画ループ+入力、他は一覧表=ui-screens廃止につき`design/opendesign/`参照) |
| `composables/` | ファイル操作(fileActions)・ポップオーバー・チャット入力 |

## 4. 編集のデータフロー(シーケンス)

どの入口でも同じ経路を通る:

```mermaid
sequenceDiagram
    participant U as UI(Controller)/AI/CLI/外部
    participant S as SharedDoc
    participant E as Engine(madake-core)
    participant B as broadcast
    participant M as Piniaミラー/外部購読者

    U->>S: Command(JSON)
    S->>E: execute(cmd)
    E->>E: 適用+逆コマンドをundoスタックへ<br>revision++
    E-->>S: Patch { revision, ops[] }
    S->>B: send(patch)
    B-->>M: Tauri: doc:patchイベント<br>Link API: SSE /events
    M->>M: applyPatch(重複revisionは破棄)
    Note over M: キャンバス再描画
```

undo/redoも同経路(`Engine::undo()`が逆Patchをbroadcast)。

## 5. 状態遷移図

### 5.1 エディタツール(`tools/controller.ts`)

```mermaid
stateDiagram-v2
    [*] --> select
    select --> wire : リボン「配線」
    select --> place : 部品挿入ダイアログ
    wire --> wire : クリック=頂点追加(直交拘束)
    wire --> select : ダブルクリック/Esc → commitWire()=Command発行
    place --> place : クリック=commitPlace() / R=回転
    place --> select : Esc
    state "ドラッグ副状態(selectのみ)" as drag {
        none --> pan : 中ボタン/Space
        none --> move : エンティティ上でドラッグ
        none --> rubber : 空白でドラッグ
        move --> none : up → move_entities Command
        rubber --> none : up → 矩形内を選択
        pan --> none : up
    }
```

ポイント: ドラッグ中は**ローカルプレビューのみ**(store未変更)。確定(pointerup/確定操作)で初めてCommandを発行する。

### 5.2 AIチャットのターン(`madake-agent`)

```mermaid
stateDiagram-v2
    [*] --> idle
    idle --> running : send(prompt) → claude CLI spawn
    running --> running : stream_event(テキストδ)<br>assistant(tool_use)=ツールチップ表示<br>MCP経由でCommand実行(patchは即UIへ)
    running --> applied : result(success)<br>applied_revisions=ターンの前後のrevisionを記録
    running --> cancelled : cancel() → プロセスkill
    running --> error : CLIエラー/パース失敗
    applied --> idle
    cancelled --> idle
    error --> idle
    note right of applied : 「元に戻す」= applied_revisions の間の<br>残っているエージェント編集を revert_turn<br>(画面は、編集が残る最新ターンにだけ表示)
```

### 5.3 Engineの履歴

```
execute(cmd) ─► undoスタックにpush、redoスタックをクリア
undo()       ─► undoからpop→逆適用→redoへpush
redo()       ─► その逆
revision     ─► execute/undo/redoすべてで単調増加(ミラーの重複排除キー)
上限         ─► undoスタックは新しいものから200件(`history.rs`の`HISTORY_LIMIT`)
```

- undo/redo は復元モードで適用する。形の検査(シートや要素があるか、idが空いているか)はするが、図面のほかの内容と突き合わせる検査(引き出し先の有無、消える段への結線など)と値の範囲の検査はしない。以前図面にあった状態は、必ずもう一度受け入れる
- 作るコマンドの生成値は履歴に残る。`add_sheet` の `id` はエンジンが実行の前に埋め、redo は undo が返した逆コマンド(`restore_sheet` など、値をすべて持つ)を適用するので、idは変わらない
- 計算で戻すと端数が残る値(移動の座標、段数を変えた端子台の位置)は、逆コマンド(`restore_moved`、`restore_terminal_attrs`)が元の値を持ち、undo/redo ではその値をそのまま書く。`revert_range` では後の編集を残すため、差分だけを戻す
- 機器表は`Engine`がコマンド(まとめて実行なら列全体)の適用後に1回`device_table::reconcile`で合わせ、戻し方は逆コマンドの先頭の`restore_devices`に残す(まとめ直しで指し先だけが変わった、編集で触っていないシンボルは`links`)。undo/redo では合わせ直さず、覚えた値をそのまま書く。`revert_range` では`restore_devices`は無い機器を足すだけにして、戻し終えてから合わせる。フットプリントとPLC割付の指し先は図面の内容だけから決まるので、逆コマンドを持たず、毎回合わせる
- まとめた適用(`apply_all`: バッチ、undo、redo、巻き戻し)の失敗は、図面の写しで戻す。ただし全部のコマンドが`rollback.rs`の一覧にあれば写しを取らず、適用済みの逆コマンドで戻す。一覧に足す条件は、失敗時に何も書き換えないことと、逆コマンドで完全に戻ること。一覧にないコマンドは写し(これまでと同じ)
- 1つの`execute`は図面の写しを取らないので、`apply`の各コマンドが、失敗するときに図面を変えないことを守る(途中で失敗しうるものは、そのコマンドの中で写しを取って戻す)
- 戻す処理の失敗(不具合)で、ロックを持ったままパニックしない。一覧のコマンドの取り消しに失敗したら、残りを戻し、履歴を捨て、revisionを進めて`HistoryCorrupt`を返す(画面は次の差分で番号が飛んだことに気付いて読み直す)。断る編集を戻せないときは、断らずに認めて差分を届ける
- 復元モードでも戻せない undo は不具合で、`CoreError::HistoryCorrupt` を返して undo 履歴を空にする(下の段はその状態を前提にするため)。図面、redo 履歴、`undo_depth` はそのまま
- undo 履歴は新しいものから200件だけを持つ。`undo_depth` は捨てた段(上限と、失敗した undo)も数える。`revert_range` と `revert_turn` は、対象の段が1つでも捨てられていれば `RevertConflict` で断り、一部だけを戻さない
- エージェントのターンはrevisionの区間を覚え、`live_edits` がその間のエージェント編集のうち図面に残っている数を返す。段は編集したときのrevisionを、undo/redo の後も持ち続けるので、残っているかは undo 履歴にあるかで決まる。巻き戻しの段は取り消した編集のrevision(`reverts`)を持ち、その段が履歴にある間は、取り消した編集を数えず、もう一度巻き戻すこともない。何も変わらなかった巻き戻しは段を積まず、履歴の一番上の段に`reverts`を足す
- 画面は図面のrevisionが変わるたびに `GET /agent/live-turns`(`agent_live_turns`)で残っている数だけを読み直す。会話は読み直さない。問い合わせは1つずつで、その間の変更は1回にまとめる
- `revert_range` は後入れ先出しではないので、状態の衝突に加えて、戻すと指す相手の無い参照や同じ名前の計算ケースが増える場合も `RevertConflict` にする

### 5.4 ファイル状態と自動保存

文書の内容ではないので`Command`ではなく、元に戻す対象でもない。`SharedDoc`が持つ。

| 図面の入れ替え方 | 保存先 | 未保存 |
|---|---|---|
| 起動直後・新規 | なし | なし |
| 開く (画面・`/api/v1/load`・`open_project`) | 開いたファイル | なし |
| 読み込み (KiCad・DXF。画面・Link API・MCP) | なし | あり |
| 自動保存・バックアップからの復元 | 元の保存先 (ファイルには書かない) | あり |
| 保存 (画面・`/api/v1/save`・`save_project`) | 書いたファイル | なし |

- 図面を置き換えるコードは`Engine::replace_project`を直接呼ばず、`SharedDoc::replace_document`を通す。通さなかった場合も、保存先は図面(`drawing_revision`)に結び付けてあるので「保存先なし」になる
- 未保存は聞かれたときにだけ調べる: 版番号が保存時と同じ→なし、シート数か要素数が違う→あり、それ以外は図面の写しを取り、エンジンのロックの外で内容のハッシュを比べて版番号ごとに覚える。比べている間に編集が進めば比べ直し、3回で追いつけなければ「あり」と答える。編集の処理は増えない。参考(releaseビルド、配線3.8万本・22.7MB): 写し約5ms、ハッシュ約60ms
- 開く・読み込む・保存する操作は、会話の読み書きまで含めて1つずつ行う(`SharedDoc::lock_files`)。ロックの順は、ファイル→会話の履歴→エンジン→ファイル状態。編集は待たせない
- MCPの`import_kicad`・`import_dxf`は、外部のクライアントからなら画面の読み込みと同じく会話を空にし、エージェントの応答中は断る。アプリ内エージェントからなら応答中の会話だけを引き継ぐ。どちらも前の図面の履歴ファイルから切り離す
- `.kicad_sch`・`.dxf`への保存は断る(読み込み元のファイルを守る)
- 画面は`doc:file`と`file_state`の写し。編集してから知らせが届くまでは未保存に見せる。上書き保存は先に状態を読み直し、図面のidを添えて送る(置き換わっていれば書かない)。名前を付けて保存は、保存先を選び始めたときのidを送る
- 保存先のパスは、Link API(127.0.0.1、ローカルのオリジンとHostのみ)の`GET /api/v1`と、外部クライアント向けMCPの`get_status`が返す。アプリ内エージェントには、API直結のツールにも、`/mcp`へつなぐCLI(インスタンスidのヘッダで見分ける)にも返さない。ログへ出さない
- 自動保存のタイマーは画面側(`stores/recovery.ts`。設定の間隔か編集50回)。書き込みはRust(`recovery.rs`)で、元の保存先はファイル状態から取る

### 5.5 重い読み取りと計算結果の覚え

読み取りはエンジンのロックを図面の写しを取る間だけ持ち、計算はロックの外で行う。

```mermaid
sequenceDiagram
    participant C as 画面 / Link API / MCP
    participant S as SharedDoc
    participant E as Engine
    participant D as DerivedCache
    C->>S: verify_report など (重いのでblocking側のスレッド)
    S->>E: ロックして snapshot() (Arcの複製と版番号)
    S->>D: 版番号とキーで探す
    alt 覚えがある
        D-->>C: 覚えた結果
    else 覚えがない
        D->>D: 写しに対して計算 (同じキーは1回だけ)
        D-->>C: 写しの版番号の結果
    end
```

- 図面は`Arc<Project>`で持つ(`command.rs`の`SharedProject`)。写しは参照の複製だけで、誰かが写しを持っている間の最初の編集だけが図面を1回複製する(copy on write)。写しは要求が終わると手放し、覚えには残さない
- キーは版番号と、要求の種類(とシート・条件)。版番号は編集・undo・redo・図面の置き換えのたびに増えるので、見た目が同じ図面に戻っても古い結果は使わない
- 図面の外の入力(ユーザーシンボルの置き場の`*.json`の中身、ngspiceの実行ファイル)は、要求のたびに目印を作り、変われば覚えをすべて捨てる。置き場を読むのは、同梱でも極数可変でもないシンボルを使う図面だけ(`symbol::reads_user_library`)。計算の前後で目印が違えば、結果も途中の表も残さない。部品DBを引く帳票(部品表)とPDFは覚えない
- 覚えるのは検証の結果、ネットリスト、線番の位置、シミュレーション、帳票のCSV、電線リストと、途中の表(接続の表・全シートのネットリスト)。最新の版の分だけで、編集・undo・redo・図面の置き換えのたびに、前の版の分をすぐ捨てる(`DerivedCache::retire`。メモリを放す処理は別スレッド)。結果は64件までで、超えると最も長く使っていないものから捨てる。配線約4.4万本・48シートで約130MB
- 計算の失敗、panic、回路計算プログラムの失敗は覚えず、次の要求で計算し直す。ロックの毒化は引き継がない
- 書き込みで計算結果を使うもの(配線の引き直し・整列・機能シートの起こし)は、写しで計算し、適用するときに版番号を比べて、変わっていれば計算し直すか断る。番号の振り直しとピン指定の結線は、1つのロックの中で計算して適用する
- 図面を変える処理は必ず`SharedDoc::edit`(か`edit_with`)を通す。patchはエンジンのロックの中で送るので、購読者には版番号の順に届く。ロックの順は、エンジン、覚えの順。覚えのロックの中でエンジンのロックを取らない
- 計画を適用する前に図面が別の図面へ置き換わっていれば断る(`drawing_revision`)。エージェントの応答が中断されたあとも、計算中だった計画は適用しない(`for_tool_call`、`cancel_agent_calls`)
- 重い処理は`SharedDoc::calculate`で始める。同時に動くのは画面から4つ、Link API・MCPから4つまで。写しは順番が来てから取り、待っている間に頼んだ側がいなくなれば始めない。保存と読み込みは対象外
- ファイルへの書き出しは、写しを取る前から書き終わるまで`lock_exports`を持ち、1つずつ行う
- 大きい図面でも短く終わる一覧(図面の取得・端子台とPLCモジュールの一覧・未配置部品・図面品質の指標)は同期コマンドのまま。検索・機器・PLCの割付表は配線約4.4万本で0.1秒を超えるので非同期にしてある。計測は`madake-mcp/tests/derived_cost.rs`
- 非同期のコマンドを使うストアは、読み込みに番号を付け、後から頼んだ分があれば古い応答を捨てる

## 6. 変更レシピ(よくある修正はどこupdate)

| やりたいこと | 触る場所(順) |
|---|---|
| 新しい編集操作 | `command.rs`にCommand追加(applyで逆コマンドを返す)→ 必要ならMCP/CLIはそのまま`execute_commands`/`exec`で使える → UIから使うならipc経由でstore.execute |
| 新しいシンボル | 静的: `symbol.rs`の`builtin_symbols()`。動的パターン追加: `dynamic_symbol()`+TS側`canvas/dynamicSymbol.ts`(両方のテストで座標突き合わせ) |
| 新しい検証ルール | `verify.rs`(ercまたはelectrical)+テスト。コード体系は`erc.*`/`elec.*` |
| 新しいMCPツール | `madake-mcp/lib.rs`の`#[tool]`メソッド追加(paramsはschemars導出) |
| 新しいLink APIエンドポイント | `link_api.rs`にハンドラ+route追加。統合テストは`tests/link_export.rs`方式(Routerへ直接oneshot) |
| 新しいCLIサブコマンド | `madake-cli/cli.rs`(enum+dispatch)+`client.rs`(LinkApiトレイト)+`format.rs`+FakeApi更新 |
| 新しいTauri IPC | `src-tauri/src/lib.rs`に`#[tauri::command]`+invoke_handler登録+`src/ipc.ts`両実装(invoke/HTTP) |
| 新しいUIパネル/画面 | **先に`design/opendesign/`でデザイン**(不足部品は`components.html`へ)→ design-system.md記載 → コンポーネント+ストア実装 → ブラウザ(1420)で実機検証 |
| 出力(SVG/PDF)の見た目 | `svg.rs`(正)+画面側は`renderer.ts`(両者は同じルールを二重実装。片方だけ変えない) |
| `.mdkproj`のフィールド追加 | `model.rs`(serde default必須)→`format_version`を上げるなら下の「6.1 版上げの段を足す」→ TS型(`ipc.ts`) |
| 部品DBの列追加 | `parts.rs`: SCHEMA_VERSION++、CREATE文とmigrate()、Part構造体、テスト |

### 6.1 版上げの段を足す

読み込み(`io.rs`の`load_project`)は次の順に進む: 版の確認(新しいファイルは断る)→ JSONを`serde_json::Value`に読む → 版が後の段の`raw`を順に実行 → `Project`へ読み込む → `typed`を順に実行 → 版番号を現行にする。`raw`を持つ段が1つも残っていないファイルは、`Value`を作らずに文字列から直接`Project`へ読み込む(大きい図面の時間とメモリーを増やさない)。

1. `model.rs`の`FORMAT_VERSION`を1つ上げ、説明コメントに互換性を書く
2. `io.rs`の`MIGRATION_STEPS`の末尾に段を1つ足す。項目を足すだけなら`added(版, "説明")`。表に抜けがあるとテストが失敗する
3. 形を変える(名前・場所・型)なら`raw: fn(&mut Value, &mut Vec<Note>)`。ネットやシンボルの種類など導き出す情報が要るなら`typed: fn(&mut Project, &mut Vec<Note>)`。`typed`が読む古い項目は「読むが書かない」項目として型に残し、`typed`が空にする。読む段が無くなったら、後の版の`raw`で消す
4. `typed`が使ってよいのは図面と同梱のシンボルライブラリだけ(利用者のフォルダ・部品DB・ネットワークは使わない)
5. 置き場の無い値と、変換で変わった印字の内容は、2番目の引数へ文章で書き出す。`load_project_with_notes`が`migration_notes`として返し、ファイルを開いた`Patch.notes`で配る。各行には種類 (`Note::check` = 要確認、`Note::changed` = 変更) を付け、`Patch.conversion`が同じ順の種類と、最初の保存で古いファイルを残す名前を運ぶ (`notes`は文字の並びのまま)。画面は確認のダイアログ (画面37) とメッセージの一覧に、CLIの`open`は「注意:」の行に出す(形式37が最初)。図面には保存しないので、知らせは開いたときの1回だけ。元の内容は6の`.bak`で確認する。自動保存と`.bak`からの復元では出ない。図面に残して利用者が消す方式(設計書の5節の`DismissMigrationNotes`)は、画面の設計が要るため入れていない
6. 既にある内容の意味や置き場が変わる段は`changes_meaning: true`にする。変換した図面の最初の保存で、古いファイルが`<名前>.v<旧版>.mdkproj.bak`としても残る(次の保存では上書きしない)。内容の違う同名の写しがあれば`<名前>.v<旧版>-2.mdkproj.bak`のように番号を足す
7. `raw`を通る読み込みでは、同じ項目が2回書かれたファイルの後の値が黙って残る(直接読む経路では断る)。`raw`は、項目が無い場合と型が違う場合にもpanicせず`Err`を返す
8. 前の版のファイルを`tests/fixtures/`に置き、開いた内容を確かめるテストを書く

### 6.2 線番を読む・書く

- 型は `madake-base/src/wire_number.rs` (モデル層)、処理は `number_table.rs`。
- 帳票などで配線の番号を読むときは、`number_table::shown` / `shown_sheet` を通す (番号の無い配線にネットの番号が入る)。図面を描く出力 (SVG・PDF・DXF・KiCad・ネットリスト・計算) は `number_table::printed_sheet` を通す (別のシートから借りる番号だけが入る)。
- 採番 (`wire_no.rs::plan_renumber`) はプロジェクトのネット単位 (`join_sheets`)。1枚を対象にしても、続きのシートの配線にも書く。
- 画面は `number_table::project_number_labels` の答え (Tauri `get_wire_number_labels`、Link API `GET /api/v1/wire-numbers`) で描く。
- 書き込みは Command `set_wire_number` (確定した番号の変更と削除は `change_issued` が無ければ断る。画面は確認のあとに付ける)。`Wire.net` を書く従来の経路は、`Engine` が編集の後に表へ取り込む。

## 7. テストの置き場所

| 対象 | 場所 | 実行 |
|---|---|---|
| コアロジック | 各`.rs`の`#[cfg(test)]`(madake-baseと、その上の3クレートに集中) | `cd src-tauri && cargo test` |
| Link API統合 | `madake-mcp/tests/link_export.rs`・`agent_api.rs`(サーバ不要、Router直呼び)。新しいファイルは`tests/it.rs`に`mod`で足す(環境変数を書き換えるものは`Cargo.toml`に単独の`[[test]]`) | `cargo test -p madake-mcp --test it <ファイル名>::` |
| AIチャット | `madake-agent/tests/`(claudeはフェイクスクリプト)。ファイルの足し方は上と同じ | `cargo test -p madake-agent --test it <ファイル名>::` |
| フロントの純ロジック | `src/**/*.test.ts`(ストア・dynamicSymbol・viewport等) | `npx vitest run` |
| UIの見た目・操作 | ブラウザ http://localhost:1420 (実バックエンド接続) | 手動/ブラウザ自動化 |
| ngspice実機 | 検出時のみ走るテスト(未導入環境ではスキップ) | 同上 |
