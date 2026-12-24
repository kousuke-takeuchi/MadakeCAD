---
id: TC-SET-008
title: 通信できない状態では更新の失敗が表示される
objective: 今すぐ確認の失敗理由が画面に表示されることを確認する
priority: medium
platforms: [macos, windows]
howto: how-to/settings/update
---
# Setup
- 配布版のMadakeCADを起動している
- インターネット接続を切断している

# Test
## Step
歯車ボタンをクリックし、［一般］の［今すぐ確認］をクリックする
## Expect
［状態］に「更新できませんでした:」で始まる文が表示される
