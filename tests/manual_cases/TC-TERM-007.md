---
id: TC-TERM-007
title: 端子番号を指定した開始番号で振り直せる
objective: 端子番号の振り直しとジャンパの追従を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/renumber-terminals
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディタが開き、X1の端子1から6の行が表示される

## Step
［自動採番］をクリックし、［開始番号］に「11」を入力する
## Expect
［プレビュー］に 1 → 11 から 6 → 16 の変更が表示される

## Step
［適用］をクリックする
## Expect
端子番号が11から16になり、［ジャンパ］列に「11-12 バー」が表示される
