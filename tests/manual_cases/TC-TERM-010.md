---
id: TC-TERM-010
title: 末尾に予備端子を追加できる
objective: 予備端子の追加で極数が増えることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/add-spare-terminals
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディターが開き、X1の端子1から6の行が表示される

## Step
［予備挿入］をクリックし、［個数:］を「2」にする
## Expect
［プレビュー］に末尾に予備を2個追加する内容が表示される

## Step
［適用］をクリックする
## Expect
端子7、8の行が追加され、状態に［予備］が表示される
