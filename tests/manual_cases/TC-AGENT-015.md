---
id: TC-AGENT-015
title: 送信前の使用量は1xと表示される
objective: 使用量の初期表示を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/agent/usage
---
# Setup
- demo-empty.mdkproj を開いている
- 会話の履歴がない

# Test
## Step
画面左の［エージェント］タブをクリックする
## Expect
入力欄と［接続中］または［未接続］の表示がある

## Step
入力欄の下の稲妻の表示を確認する
## Expect
「1x」と表示される
