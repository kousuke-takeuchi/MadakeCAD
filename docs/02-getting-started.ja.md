# はじめに: 環境構築

**English (canonical): [02-getting-started.md](02-getting-started.md)**

macOS・Windows 10/11・Linux(Debian/Ubuntu)でビルド・実行できる。ビルド依存はOSごとに異なる(§1の表)。CIは3OSでテストスイートを実行し(`.github/workflows/ci.yml`)、`release.yml`は3OSで配布物をビルドする。日々の開発はmacOSで行っているため、WindowsとLinuxのクリーンクローンは通行量が最も少ない経路である — 手順どおりに動かない箇所があればIssueで知らせてほしい。

## 1. 必要ソフトウェア

| ソフトウェア | 必須 | 入手 | 確認コマンド |
|---|---|---|---|
| Rust (rustup) | ✅ | https://rustup.rs | `cargo --version` |
| Node.js 20+ | ✅ | https://nodejs.org / nvm | `node --version` |
| ngspice | 任意 | `brew install ngspice` | `ngspice --version` |
| Claude Code CLI | 任意 | https://claude.com/claude-code | `claude --version` |
| GitHub Copilot CLI | 任意 | `npm i -g @github/copilot` | `copilot --version` |
| Ollama | 任意 | https://ollama.com | `ollama list` |
| Pen.app (Pencil) | 開発時 | https://pen.dev | - |

- **ngspice**: 電気検証の実回路解析とDCシミュレーションに使用。未導入でも検証は近似モードで動作(シミュレーションは導入案内エラー)。Linux: `apt install ngspice` / Windows: 公式インストーラ(Spice64)。既定パス以外は環境変数`MADAKE_NGSPICE`で実行ファイルを指定
- **AIチャットは「どれか1つ」のプロバイダがあれば動く**(特定のものは必須ではない)。既定はClaude Code CLI(Pro/MaxのOAuthセッションを再利用。APIキー不要)だが、Anthropic APIキー・GitHub Copilot CLI・OpenAI互換エンドポイント・ローカルのOllama・Geminiキーでも同じように動く。設定 > エージェント で選ぶ。手で作図するだけならどれも不要。詳細は[AIアシスタント > プロバイダ](09-ai-assistant.ja.md#プロバイダ)
- rustupの`cargo`は`~/.cargo/bin`に入る。PATHに無ければ `export PATH="$HOME/.cargo/bin:$PATH"`

**OS別のビルド依存**(Tauri 2):

| OS | 導入 |
|---|---|
| macOS | Xcode Command Line Tools(`xcode-select --install`) |
| Windows 10/11 | Visual Studio 2022 Build Tools の「C++によるデスクトップ開発」ワークロード、WebView2ランタイム(Windows 11には同梱) |
| Linux(Debian/Ubuntu) | `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` と、PDF出力の日本語書体として`fonts-noto-cjk`(アプリは`sans-serif`をLinux=Noto Sans CJK JP / Windows=Yu Gothic UI / macOS=Hiragino Sansへ割り当てる) |

## 2. セットアップ

```bash
git clone <このリポジトリ>
cd MadakeCAD
npm install
```

動作確認(テスト):

```bash
cd src-tauri && cargo test          # Rustワークスペース全体(初回はビルドで数分)
cd .. && npx vitest run             # フロント
npx vue-tsc --noEmit                # 型チェック
python3 scripts/gen_spec.py --check # 詳細仕様書はテストから生成される。古ければここで失敗する
python3 -m unittest discover -s freecad-addon/tests   # FreeCADアドオンの純Python部分
```

`src-tauri`での`cargo test`は`Cargo.toml`に`default-members`が無いためワークスペース全体を対象にする(`cargo test --workspace`と同じ)。

`scripts/check-all.sh`は上の検査を同時に実行し、検査ごとの結果と秒数を1つの表で出す(Rustのビルドが済んでいれば1〜2分)。Rustの検査はCIと同じ4つのライブラリクレートをテストし、続けてTauri本体を`cargo check -p madake-cad`でコンパイルだけ確認する。CIの`bundle`ジョブのインストーラは作らない。`--fast`はAPIとエージェントのクレート、Tauri本体の確認を省く。ブランチごとにpushの前に1回実行する。全体の時間の上限は180秒で、超えたら待たずに遅い検査を見つけて直す。

開発用のプロファイルはデバッグ情報を行番号だけにし、依存クレートとコアのクレート(`madake-base`・`madake-layout`・`madake-interop`・`madake-output`・`madake-core`)を`opt-level = 1`でビルドする(テストの実行が約10倍速くなる)。そのためデバッガにローカル変数は出ない。必要なときは`CARGO_PROFILE_DEV_DEBUG=full`を付けて実行する。

`madake-mcp`と`madake-agent`の統合テストは、ファイル名では拾われない。`tests/`に足したファイルは、`tests/it.rs`に`mod <名前>;`として足す(1本にまとめた実行ファイル)。環境変数を書き換えるテストは、クレートの`Cargo.toml`に単独の`[[test]]`として足す。どちらにも無いファイルがあると`it.rs`のテストが失敗する。まとめた実行ファイルの1ファイル分だけを実行するには`cargo test -p madake-mcp --test it <ファイル名>::`を使う。

アプリ起動:

```bash
npm run tauri dev                   # vite(1420) + cargoビルド + ネイティブウィンドウ
```

起動中は `127.0.0.1:9310` で内蔵サーバー(MCP `/mcp`・Link API `/api/v1`)が生きている。

配布物(`.dmg` / `.msi`+`.exe`インストーラ / `.AppImage`+`.deb`)は`npm run tauri build`で作る。CIはGitHubでリリースを公開すると3OS分を同じように作り、そのリリースへ添付する(`.github/workflows/release.yml`)。リリースのタグ`vX.Y.Z`がバージョンになり、macOSの`.dmg`(Apple silicon/Intel)・Windowsの`.msi`/`.exe`・Linuxの`.AppImage`/`.deb`/`.rpm`が付く。署名用のシークレットが登録されていれば、署名付きの更新ファイルと`latest.json`も添付され、インストール済みのアプリはこれでアプリ内アップデートを行う(設定 > 一般 > アップデート)。macOSのアプリはad-hoc署名だけ(Apple Developer IDの署名・公証なし)なので、初回起動時に「開発元を確認できません」と出る。「システム設定 > プライバシーとセキュリティ」の「このまま開く」で開ける。Windows・Linuxの配布物はまだコード署名していない。`release.yml`が作るインストーラには`madake`コマンドも同梱される(Tauriの外部バイナリ)。`scripts/prepare-sidecar.mjs`が`src-tauri/binaries/`へビルドし、ワークフローがランナー上で`bundle.externalBin`へ登録する(リポジトリの`tauri.conf.json`には登録しない。登録すると`cargo test`や`tauri dev`のたびにそのファイルが必要になるため)。手元でCLI入りのインストーラを作るときは、`node scripts/prepare-sidecar.mjs`のあと`npx tauri build --config '{"bundle":{"externalBin":["binaries/madake"]}}'`を実行する。インストーラ生成なしでコンパイルだけ確認したい場合(署名・パッケージング工程を省いて速い)は`cd src-tauri && cargo build -p madake-cad`。

## 3. madake CLI(任意)

```bash
cd src-tauri && cargo install --path crates/madake-cli   # `madake` がPATHへ
madake status                                            # 起動中アプリへの接続確認
```

## 4. AI連携(任意)

- **Claude Codeから図面編集**: リポジトリの`.mcp.json`で自動接続される(アプリ起動中に`claude`を開くだけ)
- **アプリ内チャット**: `claude`にサインイン済みであればそのまま使える(設定 > エージェント で実行ファイルパス変更可)。別の経路を使うときは**設定 > エージェント > プロバイダ**で選び、パス / URL / モデルを埋め、キーが要る経路ならキーを保存(OSキーチェーンへ入る)して**接続テスト**を押す。キー不要なのは**Ollama(ローカル)**: `ollama serve`を起動し、Capabilitiesに`tools`があるモデルをpullしてから「Ollama (ローカル)」プリセットボタンを押す

## 5. UI開発の検証経路

`npm run tauri dev` 起動中に http://localhost:1420 をブラウザで開くと、フロントがLink API経由で実バックエンドに接続される。スクリーンショット・クリック操作の検証はこの経路で行う(ネイティブウィンドウのキャプチャ不要)。

UIの見た目を変える場合は先にOpenDesign(`design/opendesign/`)でデザイン(ワークフローは[design-system](internal/design-system.md)参照)。

## 6. トラブルシューティング

| 症状 | 原因と対処 |
|---|---|
| `cargo: command not found` | rustup未導入 or PATH。`export PATH="$HOME/.cargo/bin:$PATH"` |
| ポート9310が使用中 | 別インスタンスが起動中。`MADAKE_MCP_PORT=19310 npm run tauri dev`で回避(CLIは`--port 19310`) |
| ポート1420が使用中 | 前回のviteが残留。該当プロセスをkillして再起動 |
| 検証結果に「近似モードで判定しました」(Info) | ngspice未検出。`brew install ngspice`(検出順: `MADAKE_NGSPICE`→PATH→OS既定パス) |
| シミュレーションが「ngspiceが見つかりません」 | 同上(シミュレーションはフォールバックしない仕様) |
| ブラウザで「起動エラー: Failed to fetch」 | アプリ(バックエンド)より先にページを開いた。アプリ起動後にリロード |
| CLIが「アプリが起動していません」 | `npm run tauri dev`を先に起動。別ポート時は`--port` |
| 部品DBを初期化したい | アプリ終了後に `~/Library/Application Support/MadakeCAD/parts.sqlite` を削除(再作成時にサンプル再投入) |
| テストとアプリを同時に動かしたい | テスト側は9310を使わない設計だが、ポート衝突時は`MADAKE_MCP_PORT`で分離 |
| Pen.appのMCPに繋がらない | Pen.appを起動してから(`.mcp.json`の`pencil`はアプリ起動中のみ接続可) |
