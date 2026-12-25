---
id: TC-VERIFY-004
title: 問題がないときの表示を確認できる
objective: 指摘がないプロジェクトで問題なしと表示されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/verify/read-results
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［回路図］タブをクリックし、［検証］をクリックする
## Expect
画面下部に［検証結果］が表示される

## Step
［検証結果］の見出しの下を確認する
## Expect
「問題はありません」と「電流と電圧の計算の対象はありません。」が表示される
