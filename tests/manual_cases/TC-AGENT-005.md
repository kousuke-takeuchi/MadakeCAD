---
id: TC-AGENT-005
title: APIキーは設定ファイルに書き込まれない
objective: キーがファイルに残らないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/agent/set-credentials
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- APIキーを保存していない
- 環境変数 ANTHROPIC_API_KEY、OPENAI_API_KEY、GEMINI_API_KEY を設定していない
- ［Anthropic Claude (APIキー)］を選択している

# Test
## Step
［APIキー:］に「dummy-key-for-test」を入力して［保存］をクリックする
## Expect
［キー保存済み］が表示される

## Step
ホームフォルダの .madakecad/settings.json を開いて「dummy-key-for-test」を検索する
## Expect
見つからない

## Step
設定の画面で［削除］をクリックする
## Expect
［キー未設定］が表示される
