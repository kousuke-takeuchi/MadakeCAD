---
id: TC-TERM-020
title: 端子台の予備端子が検証結果で重複しない
objective: 予備端子が検証結果で未接続のピンとして1回だけ表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/check-terminals
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［回路図］タブをクリックし、［検証］をクリックする
## Expect
画面下部に［検証結果］が表示され、`terminal.unconnected` の行がない
