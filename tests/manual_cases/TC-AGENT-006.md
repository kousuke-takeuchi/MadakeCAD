---
id: TC-AGENT-006
title: APIキーがない状態で送信すると理由が表示される
objective: 未設定のまま送信した場合の案内を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/agent/ask
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- APIキーを保存していない
- 環境変数 ANTHROPIC_API_KEY、OPENAI_API_KEY、GEMINI_API_KEY を設定していない
- ［Anthropic Claude (APIキー)］を選択している

# Test
## Step
画面左の［エージェント］タブをクリックする
## Expect
入力欄と［接続中］または［未接続］の表示がある

## Step
入力欄に「テスト」と入力して`Ctrl+Enter`（macOSは`Cmd+Enter`）で送信する
## Expect
「Anthropic APIキーが設定されていません」で始まる理由が表示され、図面は変わらない
