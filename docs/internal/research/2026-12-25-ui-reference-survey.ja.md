# 主要な電気CADのUI調査

日付: 2026-12-25 · 英語版 (正): [2026-12-25-ui-reference-survey.md](2026-12-25-ui-reference-survey.md)

## 目的

このメモは、これから設計する操作を主要な電気CADがどう配置しているかを記録します。MadakeCADは多数派の形に合わせます。独自の見た目は作りません。

表の読み方は次のとおりです。

- ACADEはAutoCAD Electricalです。EPLANはEPLAN Platform (Electric P8) です。DENKIはACAD-DENKIです。SEEはSEE Electricalです。
- 印のないリンクは、ページを取得して読んだものです。
- (s) の付いたリンクは、検索結果の抜粋だけを確認したものです。正確な文言を使う前に確認してください。
- 「未確認」は出典が見つからなかったことを示します。機能がないという意味ではありません。
- メニューの経路はバージョンで異なります。参照したページは2015から2027までです。

## 1. リボンのタブとパネル

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| ACADE | タブ順: プロジェクト、回路図、パネル、レポート、データを読み込み/書き出し、変換ツール (ほかにシンボル ビルダ) | Project, Schematic, Panel, Reports, Import/Export Data, Conversion Tools, Symbol Builder | 作業別のタブ | [日][E-rib]、[英][E-ribE] |
| ACADE | 回路図タブのパネル順 | クイック ピック、コンポーネントを挿入、コンポーネントを編集、回路クリップボード、配線/線番を挿入、配線/線番を編集、その他のツール、パワー チェック ツール | - | [日][E-rib] |
| EPLAN | ファイル (Backstage)、ホーム、挿入、編集、ビュー、ツール | File, Home, Insert, Edit, View, Tools | 挿入、編集、ビューはエディタを開いたときだけ表示。ホームのグループは、クリップボード、ページ、3D レイアウト スペース、グラフィカル プレビュー、テキスト、編集、検索 | [UI][P-ui]、[ツール タブ][P-msg] |
| EPLAN | 「デバイス」「接続」タブ | 未確認 | - | - |
| SEE | Home と Electrical のタブを持つリボン | Home, Electrical | タブの全体は未確認 | [チュートリアル][S-tut] |
| DENKI | リボンメニューに対応 | リボンメニュー対応 | タブとパネルの配置は未確認 | [機能][D-base] |
| KiCad | 上、左、右のツールバー。リボンなし | - | - | [マニュアル][K-ee] |

**多数派の形。** 商用の電気CADは、作業別のタブを持つリボンを使います。タブ内のグループは、挿入、編集、配線、確認という作業順に並びます。

**MadakeCADの方針。** ACADEの順にします。順序はプロジェクト、回路図、パネル、レポート、データを読み込み/書き出しです。回路図タブのパネルは、コンポーネントを挿入、コンポーネントを編集、配線/線番を挿入、配線/線番を編集の順にします。

## 2. 交点、信号の参照、文字

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| ACADE | 回路図 > 配線/線番を挿入 > 交点マークを挿入 (ドロップダウン) | 交点マークを挿入、角度付きティー マーカーを挿入 (Insert Dot Tee Markers, Insert Angled Tee Markers) | 交点かその近くをクリック。スペースか Enter で4方向を切り替え、Esc で終了。図面プロパティで自動挿入も可能 | [日][E-tee]、[英 (s)][E-teeE] |
| ACADE | 回路図 > 配線/線番を挿入 > 呼び合い矢印 (ドロップダウン) | 呼び合い矢印、発側矢印、着側矢印 (Source / Destination Signal Arrow) | 配線の端の近くをクリックし、[発側 - 呼び合いコード] で一意のコードを入力 (説明は任意)。着側は同じコードを指定 | [日][E-arrow] |
| EPLAN | 挿入 > シンボル | T 分岐、ダブル ジャンクション (T-node) | ボタンを選び、方向のダイアログでバリアントを選んで配置。[ポイントとして描画する] も選択可能 | [日][P-tee] |
| EPLAN | 挿入 > シンボル > 中継ポイント | 中継ポイント (interruption point) | クリックで配置し、[中継ポイント] タブの [表示 DT] を入力。[...] で既存の中継ポイントも選択可能 | [日][P-int] |
| EPLAN | 挿入 > ケーブル / 接続 > 接続 (ドロップダウン) | 電位定義ポイント (potential definition point) | 接続上に配置 | [英 (s)][P-pdp] |
| EPLAN | 挿入 > テキスト (ホーム > テキストからも可) | テキスト | プロパティの [テキスト] タブで入力。改行は Ctrl+Enter | [英 (s)][P-text] |
| DENKI | 配線のコマンド | 交点マーク自動発生、渡り線呼合い処理 | 交点マークは自動で発生。渡り線の呼合いは自動作図が処理 | [機能][D-base] |
| KiCad | 右ツールバー | Junction、ローカル/グローバル/階層ラベル | 配線の始点や終点が配線上にあると、交点が自動で追加 | [マニュアル][K-ee] |
| SEE | Electrical リボン | Potential (Top は F11、Bottom は F12)、配線参照の矢印 | 同じ名前で参照が連結 | [チュートリアル][S-tut] |
| SEE | クイック アクセス | テキスト (Ctrl+T)、編集 (Ctrl+E) | 入力してからクリックで配置 | [チュートリアル][S-tut] |

**多数派の形。** T分岐の交点マークは自動で入ります。手動の挿入コマンドは補助です。ページをまたぐ接続は参照シンボルを配置し、共通のコードや名前で対応付けます。

**MadakeCADの方針。** 交点は自動で挿入します。交点マークを挿入と呼び合い矢印 (発側矢印、着側矢印) は「配線/線番を挿入」に置きます。矢印のダイアログにはコードと説明を置き、既存のコードを一覧表示します。文字は配置して入力する単純なコマンドにします。

## 3. 回転とミラー

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| ACADE | 回路図 > コンポーネントを編集 > コンポーネントを修正 (ドロップダウン) | コンポーネントを逆向き/反転 (Reverse/Flip Component) | 接続が2つの部品が対象。図形だけ、または属性を含めて反転 | [日][E-man]、[英 (s)][E-manE] |
| ACADE | 同じドロップダウンとパネル | スクート、位置合わせ、コンポーネントを移動、NO/NC 切り替え | 図面上で対象を選択 | [日][E-man] |
| ACADE | 挿入時 | - | シンボルの向きは下の配線に追従。汎用の部品回転コマンドは未確認。一覧にあるのはコネクタ回転のみ | [挿入 (s)][E-ins]、[コマンド][E-cmd] |
| EPLAN | 編集タブ > グラフィックス | 回転、ミラー | 選択して基準点か軸を指定。シンボルは90度単位、軸は水平か垂直。Ctrl で元の要素を残す | [日 経路][P-rot]、[日 手順][P-rot29] |
| EPLAN | 挿入中 | - | Tab で接続方向を回転。Ctrl とマウスでバリアントを切り替え。グラフィックの回転は Ctrl+R | [英 (s)][P-rotE] |
| KiCad | 配置中と配置後のキーと右クリック | R、X、Y | キーを押す | [マニュアル][K-ee] |
| DENKI、SEE | 未確認 | 未確認 | - | - |

**多数派の形。** 回転とミラーは、配置中にも選択中にも使えます。キーとコマンドの両方があり、90度単位です。

**MadakeCADの方針。** 回転とミラーを「コンポーネントを編集」と右クリックメニューに置きます。配置中と選択中は、KiCadと同じR、X、Yキーを受け付けます。

## 4. 現在の配線タイプ、線色、サイズ

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| ACADE | 回路図 > 配線/線番を編集 > 配線タイプを修正 (ドロップダウン) | 配線タイプ作成/編集、配線タイプ変更/変換、配線タイプを同期 | 列は使用済み、配線色、サイズ、画層名 (ユーザー列あり)。[選択した値を既定にする] で現在のタイプを設定。画層名は色とサイズから生成 (例 RED_20) | [日 手順][E-wt]、[日 ダイアログ][E-wtd] |
| ACADE | 配線の作図中 | 配線タイプ設定 | プロンプトに現在のタイプを表示。T を入力するとダイアログで変更 | [日][E-wire] |
| DENKI | 電線情報編集、ユーザー定義配線 | 線種類、電線サイズ、電線色、回路区分 | 定義した配線の情報を線番へ自動転記。画面の配置は未確認 | [販売店の機能一覧][D-kb] |
| EPLAN | 挿入 > ケーブル / 接続 > 配置 | 接続定義ポイント | 接続線上に配置し、[接続定義ポイント] タブで設定。色と断面積の欄の正確な名称は未確認 | [日][P-cdp] |
| KiCad | 配線のプロパティ (E) かネットクラス | 幅、色、線種 | 選択かネットクラスで指定。電線サイズの概念なし | [マニュアル][K-ee] |

日本の電線サイズ 0.3、0.5、0.75、1.25、2、3.5、5.5、8、14、22、38、60、100 sq は、今回の調査では JIS C 3307 と照合できていません。sq 専用の選択欄を示す製品も確認できませんでした。

**多数派の形。** 現在の配線タイプは、色とサイズを組にした1項目です。表から選択します。色とサイズを別々の欄にはしません。作図中のキー操作で選び直せます。

**MadakeCADの方針。** 「配線/線番を挿入」に現在のタイプを1つのボタンで表示します。表示例は「赤 0.75sq」です。クリックすると表を表示します。表の列は使用済み、線色、サイズ(sq)、名前で、[既定にする] を置きます。作図中の T キーでも同じ表を開きます。

## 5. ズーム

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| AutoCAD | ZOOM コマンド | オブジェクト範囲(E)、図面全体(A)、窓(W)、選択オブジェクト(O)、前画面(P)、リアルタイム | コマンドのオプション | [日][A-zoom] |
| AutoCAD | ナビゲーション バー (作図領域の端に固定または浮動) | 画面移動、ズーム、オービット | ズームのツールをクリック | [日][A-nav] |
| EPLAN | エディタのステータス バー、キー、ホイール | ズーム (ウィンドウまたはページ全体)、ウィンドウのズーム、100% 表示 | Alt+3 でページ全体。中ボタンのドラッグで画面移動 | [ステータス バー][P-ui]、[日][P-zoom]、[Alt+3 (s)][P-zoomE] |
| KiCad | 上ツールバー、ホイール | Zoom In、Zoom Out、Zoom to Page、Zoom to Objects | ホイールで拡大縮小、中か右のドラッグで移動 | [マニュアル][K-ee] |
| ACADE、DENKI | AutoCAD に準じる (DENKI は AutoCAD か BricsCAD 上で動作) | - | - | [DENKI の基盤][D-2018] |
| SEE | 未確認 | - | - | - |

**多数派の形。** ホイールで拡大縮小し、中ボタンのドラッグで画面を移動します。ページ全体、窓、範囲のコマンドは作図領域の近くにあります。割合を入力する欄は、どの出典にもありませんでした。

**MadakeCADの方針。** ステータス バーの右側にページ全体、窓ズーム、選択オブジェクト、現在の割合を置きます。表示タブを設ける場合は、同じコマンドを置きます。

## 6. シート (ページ) の操作

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| ACADE | プロジェクト マネージャで図面を右クリック | 開く、閉じる、コピー、除去、置換、名前変更、図面プロパティ、プロジェクトの既定を適用、貼り付け、設定の比較 | 右クリックメニュー。順序はドラッグ アンド ドロップで変更 | [日][E-pm]、[ドラッグ (s)][E-pmE] |
| ACADE | プロジェクト名を右クリック | 新規図面、図面を追加、並べ替え、プロジェクト表題欄を更新、図面リスト レポート、プロパティ | 右クリックメニュー | [日][E-pm] |
| ACADE | プロジェクト > その他のツール > プロジェクト表題欄を更新 | Title Block Update | 値 (図面の説明、図面 %D、シート %S、%S の再シーケンス) を選んで OK | [日][E-tb] |
| EPLAN | ホーム > ページ > 新規 | 新規、ページ プロパティ | [新規ページ] ダイアログ。削除は右クリックの [削除] | [日][P-new] |
| EPLAN | ホーム > ページ > 番号付け、右クリックの名前の変更 | 番号付け、名前の変更 | [ページの番号付け] で開始番号と増分を入力。重複する場合はプレビュー。ドラッグで移動、Ctrl とドラッグでコピー | [日][P-num] |
| EPLAN | ホーム > クリップボード、または右クリック | コピー、挿入 | 貼り付け時に構造のダイアログを表示し、再番号付けも可能 | [英][P-copy] |
| EPLAN | 右クリック > プロパティ | ページ プロパティ | 項目を編集。ページ説明と図面番号はリスト表示で直接編集可能 | [英][P-prop]、[日][P-num] |
| SEE | ワークスペースの右クリック、Home リボン (Alt+N) | New Page | [Page Information] ダイアログ。ページの文字列が表題欄に反映 | [チュートリアル][S-tut] |
| KiCad | 階層ナビゲータの右クリック、Edit メニュー | Edit page number、Rename | 表題欄にページ番号を表示 | [マニュアル][K-ee] |

**多数派の形。** 新規、コピー、名前変更、削除、プロパティは、ページ一覧の右クリックメニューが中心です。表題欄の文字は、ページとプロジェクトのプロパティから反映します。

**MadakeCADの方針。** ページ一覧の右クリックメニューは、新規図面、コピー、名前変更、番号付け、削除、図面プロパティにします。順序はドラッグ アンド ドロップで変更します。番号付けでは開始番号と増分を入力します。

## 7. 複数オブジェクトの一括編集

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| AutoCAD | プロパティ パレット | \*各種\* (\*VARIES\*) | 共通のプロパティのみ表示。値が異なる欄は \*各種\*。入力した値は全対象に適用 | [日][A-prop]、[日 共通項目][A-prop2] |
| EPLAN | プロパティ ダイアログ、プロパティ概要 (ホーム > 編集 > プロパティ概要) | <<...>> | 値が異なる欄は <<...>>。上書きすると同じ種類の全対象に適用 | [日][P-multi] |
| EPLAN | ホーム > 編集 > テーブル内、ナビゲーターの右クリック | テーブル内で編集 | 1オブジェクトが1行。種類ごとにタブ | [英 (s)][P-table]、[日 右クリック][P-msg] |
| ACADE | プロジェクト全体のユーティリティ、カタログ割り当てをコピー | プロジェクト全体のユーティリティ、選択した属性を編集 | コマンド説明は簡潔 | [日 コマンド][E-cmd] |
| KiCad | Properties Manager、Symbol Fields Table | - | 選択した各要素に適用。全シンボルを表で編集 | [マニュアル][K-ee] |
| DENKI | 属性の編集 | 属性一括置換、文字列編集（表形式） | 表形式の編集 | [機能][D-base] |

注: AutoCADの日本語ヘルプの表記は \*各種\* です。\*多種\* ではありません。

**多数派の形。** プロパティ画面は共通の項目を表示し、値の違いを記号で示します。入力した値は全対象に書き込みます。大量の編集には表を使います。

**MadakeCADの方針。** 共通の項目のみを表示し、値が異なる欄は \*各種\* にします。適用は1回の元に戻す操作にまとめます。テーブル内で編集は後の段階で検討します。

## 8. コマンドが失敗したときの通知

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| AutoCAD | コマンド ウィンドウ | 例 "Unknown command" | 文言はコマンド履歴に残る | [サポート (s)][A-unk] |
| AutoCAD | ステータス バーのアイコンとバルーン | 通知 | システム変数の監視で使用。コマンドのエラー全般ではない | [日 (s)][A-bal] |
| EPLAN | システム メッセージ ダイアログ、ステータス バー右端のエラー アイコン、右下の通知 (ユーザー設定) | システム メッセージ | 通知内のリンクでダイアログを表示。ダイアログを確認して閉じるとアイコンは消える | [日][P-sys] |
| KiCad | 下部のメッセージ パネルとステータス バー | - | 失敗時の文言は未確認 | [マニュアル][K-ee] |

**多数派の形。** エラーはウィンドウ下部の残る場所に記録します。通知はその場所へ案内する補助です。

**MadakeCADの方針。** ステータス バーから開くメッセージ履歴を用意します。失敗したら右下に短い通知を表示し、ステータス バーにエラー アイコンを表示します。通知だけを唯一の記録にはしません。

## 9. 自動保存、バックアップ、修復

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| AutoCAD | オプション > 開く/保存 > ファイルの安全確保 | 自動保存、間隔(分) | 設定のみ。自動保存の表示器は未確認。成功時はコマンドラインに表示 | [日][A-auto]、[文言 (s)][A-autoM] |
| AutoCAD | 図面修復管理パレット (異常終了後、または DRAWINGRECOVERY) | 図面修復管理、バックアップ ファイル、詳細、プレビュー | 図面ごとに修復、自動保存、バックアップ、元のファイルを一覧表示。メニューは すべての図面を開く、開く、除去、プロパティ | [日][A-rec]、[ファイル (s)][A-rec2] |
| AutoCAD | エクスプローラ | .bak | 拡張子を .dwg に変更して復元 | [日][A-bak] |
| EPLAN | ファイル > プロジェクト管理 > オーガナイズ > 復元 | プロジェクトの復元 | バックアップ ディレクトリと保存先を選択。開いているプロジェクトを上書きすると現在の変更が失われる旨を警告 | [日][P-rest] |
| EPLAN | 自動保存 | 未確認 | - | - |
| KiCad | 設定 | Auto save、Automatically backup projects、Maximum backups to keep | 設定のみ | [マニュアル][K-main] |
| KiCad | Auto-Save Recovery ダイアログ (開発版のソース) | File、Saved version、Auto-saved copy | ファイルごとに選択。ボタン名 Restore、Keep Current、Keep Both は抜粋のみ | [ソース][K-rec]、[(s)][K-recS] |
| SEE | システム設定、ページの右クリック | Automatic backup of pages、Load Backup | ページの以前の内容を復元 | [チュートリアル][S-tut] |

**多数派の形。** 自動保存は画面に出さずに実行し、設定で調整します。異常終了後は、保存版と修復版を一覧で示して利用者が選びます。手動の復元は別のコマンドです。

**MadakeCADの方針。** 未保存の印のほかに自動保存の表示器は置きません。異常終了後は「図面修復」を表示します。保存済みの図面と自動保存された図面を日時付きで並べます。.bak の復元用に [ファイル] > [バックアップから復元] を置きます。

## 10. 配線の自動化、整頓、回路の生成

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| ACADE | 回路図 > コンポーネントを挿入 > 回路ビルダ (ドロップダウン) | 回路ビルダ | [回路選択] ダイアログで構成して挿入。保存した回路は [保存済み回路を挿入] | [日 (s)][E-cb]、[コマンド][E-cmd]、[パネル][E-panel] |
| ACADE | コンポーネントを修正、配線/線番を編集 | 位置合わせ、スクート、配線ギャップを修正 | 選択に対する手動操作。全配線の引き直しは未確認 | [日][E-man]、[日][E-err] |
| EPLAN | 自動 | 自動接続 (autoconnecting) | 向かい合う接続ポイントを自動で接続。参照した出典に引き直しコマンドはなし | [英 (s)][P-auto] |
| EPLAN | ホーム > ページ > ページ マクロ > 挿入、ウィンドウ/シンボル マクロ | ページ マクロ、ウィンドウ マクロ / シンボル マクロ | マクロを選んで配置 | [日][P-mac] |
| EPLAN | Cogineer、eBuild | Cogineer (s)、eBuild は未確認 | 別製品の構成ツール | [Cogineer (s)][P-cog] |
| DENKI | 自動作図、ACAD-IO | 自動作図、IO図自動作成 | データから図面を生成 | [機能][D-base]、[概要][D-rel] |
| KiCad | 未確認 | - | - | - |

**多数派の形。** テンプレートからの生成は、リボンの挿入コマンドから構成ダイアログを開きます。整頓は、選択に対する位置合わせのコマンドで行います。

**MadakeCADの方針。** テンプレートと下書きは「コンポーネントを挿入」に置きます。整列は「コンポーネントを編集」の位置合わせにします。引き直しは「配線/線番を編集」に置き、選択があれば選択を、なければシート全体を対象にします。どれも1回の元に戻す操作にまとめます。シート全体の引き直しは前例を確認できていないため、副次的なボタンにします。

## 11. 検証結果と「未実行」の状態

| 製品 | 場所 | 名称 (日 / 英) | 操作 | 出典 |
|---|---|---|---|---|
| EPLAN | ツール > レビュー > メッセージ、ビュー > ナビゲーター > 開く > メッセージ管理 | メッセージ管理: 状態、カテゴリ、番号、ページ、レイアウト スペース、DT、メッセージ テキスト、完了など | フィルター、プロジェクトのチェック、移動 (グラフィックス)、テーブル内で編集 | [日][P-msg] |
| EPLAN | カテゴリ | エラー、警告、注意 (英語版の error, warning, note。日本語の表記は未確認) | カテゴリで絞り込み。[完了] で解決済みを記録。F1 でメッセージのヘルプ | [英 (s)][P-chk] |
| ACADE | レポート > 回路図 > 監査 / 図面監査 | 監査、図面監査 | エラー件数、詳細、ジャンプかダブルクリック、無視としてマーク、無視した問題を非表示、書き出し | [日][E-err] |
| KiCad | ERC ダイアログ (上ツールバー) | Run ERC、Violations、Ignored Tests、Exclusions | 下部に件数と絞り込みのチェックボックス。右クリックで除外、重大度の変更、無視。Delete Marker、Save | [マニュアル][K-ee] |
| DENKI | チェックのコマンド | 図面チェック、呼合先一覧 | 図面チェックは結果を一覧表示 | [機能][D-base]、[2018][D-2018] |
| KiCad シミュレータ | Simulation > Run Simulation | - | 失敗の原因はメッセージ出力に表示。失敗や未実行の文言は未確認 | [マニュアル][K-ee] |
| 全製品 | 「未評価」「未実行」の状態 | 未確認 | - | - |

**多数派の形。** 結果は一覧で示します。重大度、絞り込み、該当箇所への移動、除外や完了の記録、書き出しを備えます。

**MadakeCADの方針。** 列はカテゴリ、番号、ページ、機器、メッセージ テキストにします。エラー、警告、注意の絞り込みに件数を表示します。ダブルクリックで該当箇所へ移動します。無視としてマーク、無視した問題を非表示、書き出しを用意します。未実行と解析失敗は「0 件」にせず、理由を添えた別の状態で表示します。この最後の点は、前例を確認できていないため独自の提案です。

## 出典

すべて 2026-12-25 に参照しました。(s) の付いたものは検索結果の抜粋のみを確認しました。ほかはページを読みました。

- https://help.autodesk.com/cloudhelp/2015/JPN/AutoCAD-Electrical/files/GUID-B81D27A9-EE78-4FCA-B4F4-74BE3012616B.htm
- https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-Electrical/files/GUID-B81D27A9-EE78-4FCA-B4F4-74BE3012616B.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-C30C4FB5-6ACA-4B67-8946-433097C6B441.htm
- https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-C30C4FB5-6ACA-4B67-8946-433097C6B441.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-1A9583B1-BE8D-4823-BF01-AB6B081719C5.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-3607387D-423E-4091-A2F2-733F5F7090FA.htm
- https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Electrical/files/GUID-3607387D-423E-4091-A2F2-733F5F7090FA.htm (s)
- https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-6F47B8CA-48DE-4543-8B6B-D1CF84DF52DE.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-33E21585-A333-42FF-AC86-9EE541B7FB77.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-FF4EBBDF-3143-4C3C-A999-5538F8361196.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-2343FAB6-7D7F-439E-A45F-CB1E9DE8719D.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-936BB8A9-9C01-4AC6-B833-CB97700A7203.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm
- https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-6D920D0D-A334-4889-88D8-A99750CCD25B.htm
- https://help.autodesk.com/cloudhelp/2020/JPN/AutoCAD-Electrical/files/GUID-AEBFA6B8-3ED3-4BAD-BCD0-9B399541A8BC.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-0E5E8F72-6D2D-4371-9C83-E8E60C214E42.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-6FA7EA84-AA87-4009-BDEB-10163DF4A1AF.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/userinterface_k_hintergrund.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/msgmanagementgui_d_meldungsverwaltung.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2026/Content/htm/egedgui_h_verbindungsstueckeeinfuegen.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/interruptionpointgui_h_abbruchstelleneinfuegen.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/potentialbrowsergui_h_pdpzeichnen.htm (s)
- https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/gededitgui_h_texte.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/gededitgui_h_elementedrehenspiegeln.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2.9/Content/htm/gededitgui_h_elementedrehenspiegeln.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/gededitgui_k_tastaturbefehle.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2026/Content/htm/connectionbrowsergui_h_definitionspunktezeichnen.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/gededitgui_h_zoom.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/gededitgui_k_tastaturbefehle.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_seitenanlegen.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_seitennummerieren.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2023/Content/htm/pagebrowsergui_h_seitenkopieren.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_eigenschaftenbearbeiten.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2022/Content/htm/multipleselection_k_prinzip.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/functiondatagridgui_h_tabellarischbearbeiten.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2027/Content/htm/errorhelp_k_start.htm
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/bakrestoredlggui_h_projektewiederherstellen.htm
- https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/connectionbrowsergui_k_prinzipverbindungen.htm (s)
- https://www.eplan.help/ja-jp/infoportal/content/Plattform/2022/Content/htm/macrosgui_h_makrosauswaehlen.htm
- https://www.eplan.help/help/cogineercloud/en-us/Content/htm/cogineer_d_mtypical_edit.htm (s)
- https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/msgmanagementgui_h_prueflauf.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-66E7DB72-B2A7-4166-9970-9E19CC06F739.htm
- https://help.autodesk.com/cloudhelp/2024/JPN/AutoCAD-Core/files/GUID-17225A0F-7A50-41B9-8404-7D415518DEFB.htm
- https://help.autodesk.com/cloudhelp/2023/JPN/AutoCAD-DidYouKnow/files/GUID-94C065AB-FF9E-4752-B778-23D2FBB87E18.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-0AA644F1-1165-492F-A4D1-3EDA8598C644.htm
- https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Palettes-will-not-display-in-AutoCAD.html (s)
- https://help.autodesk.com/cloudhelp/2023/JPN/AutoCAD-DidYouKnow/files/GUID-BE77D014-8D90-45C8-A55E-5609062E3E0F.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-LT/files/GUID-581EC8CE-F025-4EE4-8449-BA739C7FC275.htm
- https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Understanding-AutoCAD-backup-and-autosave-files.html (s)
- https://help.autodesk.com/cloudhelp/2022/JPN/AutoCAD-Core/files/GUID-3F8671B7-B5E7-4092-96C7-C7C330E6C06C.htm
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-693352C5-E324-4827-A435-49B07E089893.htm (s)
- https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-LT/files/GUID-F930FDF6-0AAB-439E-8D14-6AC90BC4596F.htm
- https://www.alfatech.jp/products/acad-denki/baseFunction.html
- https://www.cadjapan.com/products/items/acad_denki/function.html
- https://kbconsul.net/acad-denki/acad-denki-func/
- https://www.alfatech.jp/global-image/units/upfiles/8078-1-20170718160102.pdf
- https://www.ige-xao.com/wp-content/uploads/SEE_Electrical_V8R2_IEC_Tutorial.pdf
- https://docs.kicad.org/9.0/ja/eeschema/eeschema.html
- https://docs.kicad.org/9.0/ja/kicad/kicad.html
- https://docs.kicad.org/doxygen/dialog__autosave__recovery_8cpp_source.html

[E-rib]: https://help.autodesk.com/cloudhelp/2015/JPN/AutoCAD-Electrical/files/GUID-B81D27A9-EE78-4FCA-B4F4-74BE3012616B.htm
[E-ribE]: https://help.autodesk.com/cloudhelp/2015/ENU/AutoCAD-Electrical/files/GUID-B81D27A9-EE78-4FCA-B4F4-74BE3012616B.htm
[E-tee]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-C30C4FB5-6ACA-4B67-8946-433097C6B441.htm
[E-teeE]: https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-C30C4FB5-6ACA-4B67-8946-433097C6B441.htm
[E-arrow]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-1A9583B1-BE8D-4823-BF01-AB6B081719C5.htm
[E-man]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-3607387D-423E-4091-A2F2-733F5F7090FA.htm
[E-manE]: https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Electrical/files/GUID-3607387D-423E-4091-A2F2-733F5F7090FA.htm
[E-ins]: https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-6F47B8CA-48DE-4543-8B6B-D1CF84DF52DE.htm
[E-cmd]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-33E21585-A333-42FF-AC86-9EE541B7FB77.htm
[E-wt]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-FF4EBBDF-3143-4C3C-A999-5538F8361196.htm
[E-wtd]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-2343FAB6-7D7F-439E-A45F-CB1E9DE8719D.htm
[E-wire]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-936BB8A9-9C01-4AC6-B833-CB97700A7203.htm
[E-pm]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm
[E-pmE]: https://help.autodesk.com/cloudhelp/2025/ENU/AutoCAD-Electrical/files/GUID-79E83296-12EF-43D9-87A8-E127519FF784.htm
[E-tb]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-6D920D0D-A334-4889-88D8-A99750CCD25B.htm
[E-cb]: https://help.autodesk.com/cloudhelp/2020/JPN/AutoCAD-Electrical/files/GUID-AEBFA6B8-3ED3-4BAD-BCD0-9B399541A8BC.htm
[E-panel]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-0E5E8F72-6D2D-4371-9C83-E8E60C214E42.htm
[E-err]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Electrical/files/GUID-6FA7EA84-AA87-4009-BDEB-10163DF4A1AF.htm
[P-ui]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/userinterface_k_hintergrund.htm
[P-msg]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/msgmanagementgui_d_meldungsverwaltung.htm
[P-tee]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2026/Content/htm/egedgui_h_verbindungsstueckeeinfuegen.htm
[P-int]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/interruptionpointgui_h_abbruchstelleneinfuegen.htm
[P-pdp]: https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/potentialbrowsergui_h_pdpzeichnen.htm
[P-text]: https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/gededitgui_h_texte.htm
[P-rot]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/gededitgui_h_elementedrehenspiegeln.htm
[P-rot29]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2.9/Content/htm/gededitgui_h_elementedrehenspiegeln.htm
[P-rotE]: https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/gededitgui_k_tastaturbefehle.htm
[P-cdp]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2026/Content/htm/connectionbrowsergui_h_definitionspunktezeichnen.htm
[P-zoom]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/gededitgui_h_zoom.htm
[P-zoomE]: https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/gededitgui_k_tastaturbefehle.htm
[P-new]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_seitenanlegen.htm
[P-num]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_seitennummerieren.htm
[P-copy]: https://www.eplan.help/en-us/infoportal/content/Plattform/2023/Content/htm/pagebrowsergui_h_seitenkopieren.htm
[P-prop]: https://www.eplan.help/en-us/infoportal/content/Plattform/2025/Content/htm/pagebrowsergui_h_eigenschaftenbearbeiten.htm
[P-multi]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2022/Content/htm/multipleselection_k_prinzip.htm
[P-table]: https://www.eplan.help/en-us/infoportal/content/Plattform/2022/Content/htm/functiondatagridgui_h_tabellarischbearbeiten.htm
[P-sys]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2027/Content/htm/errorhelp_k_start.htm
[P-rest]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2025/Content/htm/bakrestoredlggui_h_projektewiederherstellen.htm
[P-auto]: https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/connectionbrowsergui_k_prinzipverbindungen.htm
[P-mac]: https://www.eplan.help/ja-jp/infoportal/content/Plattform/2022/Content/htm/macrosgui_h_makrosauswaehlen.htm
[P-cog]: https://www.eplan.help/help/cogineercloud/en-us/Content/htm/cogineer_d_mtypical_edit.htm
[P-chk]: https://www.eplan.help/en-us/infoportal/content/Plattform/2.9/Content/htm/msgmanagementgui_h_prueflauf.htm
[A-zoom]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-66E7DB72-B2A7-4166-9970-9E19CC06F739.htm
[A-nav]: https://help.autodesk.com/cloudhelp/2024/JPN/AutoCAD-Core/files/GUID-17225A0F-7A50-41B9-8404-7D415518DEFB.htm
[A-prop]: https://help.autodesk.com/cloudhelp/2023/JPN/AutoCAD-DidYouKnow/files/GUID-94C065AB-FF9E-4752-B778-23D2FBB87E18.htm
[A-prop2]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-0AA644F1-1165-492F-A4D1-3EDA8598C644.htm
[A-unk]: https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Palettes-will-not-display-in-AutoCAD.html
[A-bal]: https://help.autodesk.com/cloudhelp/2023/JPN/AutoCAD-DidYouKnow/files/GUID-BE77D014-8D90-45C8-A55E-5609062E3E0F.htm
[A-auto]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-LT/files/GUID-581EC8CE-F025-4EE4-8449-BA739C7FC275.htm
[A-autoM]: https://www.autodesk.com/support/technical/article/caas/sfdcarticles/sfdcarticles/Understanding-AutoCAD-backup-and-autosave-files.html
[A-rec]: https://help.autodesk.com/cloudhelp/2022/JPN/AutoCAD-Core/files/GUID-3F8671B7-B5E7-4092-96C7-C7C330E6C06C.htm
[A-rec2]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-Core/files/GUID-693352C5-E324-4827-A435-49B07E089893.htm
[A-bak]: https://help.autodesk.com/cloudhelp/2025/JPN/AutoCAD-LT/files/GUID-F930FDF6-0AAB-439E-8D14-6AC90BC4596F.htm
[D-base]: https://www.alfatech.jp/products/acad-denki/baseFunction.html
[D-rel]: https://www.cadjapan.com/products/items/acad_denki/function.html
[D-kb]: https://kbconsul.net/acad-denki/acad-denki-func/
[D-2018]: https://www.alfatech.jp/global-image/units/upfiles/8078-1-20170718160102.pdf
[S-tut]: https://www.ige-xao.com/wp-content/uploads/SEE_Electrical_V8R2_IEC_Tutorial.pdf
[K-ee]: https://docs.kicad.org/9.0/ja/eeschema/eeschema.html
[K-main]: https://docs.kicad.org/9.0/ja/kicad/kicad.html
[K-rec]: https://docs.kicad.org/doxygen/dialog__autosave__recovery_8cpp_source.html
[K-recS]: https://docs.kicad.org/doxygen/dialog__autosave__recovery_8cpp_source.html
