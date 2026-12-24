---
id: TC-VERIFY-002
title: 再検証で編集後の内容が反映される
objective: 編集後の再検証で結果が更新されることを確認する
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
図面の L1 を選択し、Delete キーで削除する
## Expect
［検証結果］の一覧は変わらない

## Step
［再検証］をクリックする
## Expect
erc.dangling_wire の行が表示される
