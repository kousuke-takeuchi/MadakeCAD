---
id: TC-EDIT-053
title: 通り道の幅と盤レイアウトシートの制限
objective: 入力の確認と実行できないシートを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/arrange
---
# Setup
- 回路図シートと盤レイアウトのシートがある

# Test
## Step
回路図シートで［部品の並べ直し］を開き、［配線の通り道の幅］に「11」と入力する
## Expect
「2.5 mm の倍数を入力してください。」と表示され、［並べ直す］を選択できない
## Step
画面を閉じ、盤レイアウトのシートで［回路図］タブの［部品の並べ直し］をクリックする
## Expect
ボタンは無効の表示で、画面は開かない
