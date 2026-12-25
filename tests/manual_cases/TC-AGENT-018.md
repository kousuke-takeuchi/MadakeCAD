---
id: TC-AGENT-018
title: シートを指定しない指示は、表示中のシートが対象になる
objective: エージェントが表示中のシートを作業の対象にすることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/agent/ask
---
# Setup
- demo-conveyor.mdkproj を開いている
- 使えるプロバイダを設定している
- 「入出力」シートを表示している

# Test
## Step
画面左の［エージェント］タブの入力欄に「このシートの空いている場所に「確認用」という文字を追加して」と入力して送信する
## Expect
「入出力」シートに「確認用」が追加され、1枚目の「制御回路」シートは変わらない
