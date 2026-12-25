---
id: TC-VERIFY-009
title: 図面を編集すると検証が未実行になる
objective: 前回の件数が表示され、検証を実行すると更新されることを確認する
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
帯に「未実行」と「図面を変更したあと、検証を実行していません。前回の結果:」で始まる文が表示される

## Step
［検証を実行］をクリックする
## Expect
帯の「未実行」がなくなり、見出しのボタンが［再検証］になる
