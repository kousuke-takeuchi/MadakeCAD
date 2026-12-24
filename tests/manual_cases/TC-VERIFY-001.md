---
id: TC-VERIFY-001
title: 画面から図面を検証できる
objective: プロジェクト全体の検証結果と件数が表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/verify/run
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［回路図］タブをクリックし、［検証］をクリックする
## Expect
画面下部に［検証結果］が表示される

## Step
画面下のステータスバーを確認する
## Expect
「検証完了: エラー 0 / 警告」で始まるメッセージが表示される
