---
id: TC-PLC-002
title: PLC I/O割付表の信号名を保存できる
objective: 入力した信号名とコメントが保存され、開き直しても表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/plc/io-table
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「入出力」シートに PLC1 が配置されている

# Test
## Step
［レポート］タブの［PLC I/O割付表］をクリックし、［モジュール:］で PLC1 を選択する
## Expect
8行の表が表示される

## Step
1行目の［信号名］に「手動送り」と入力する
## Expect
［保存］がクリックできる状態になる

## Step
［保存］をクリックする
## Expect
［保存］がクリックできない状態になる

## Step
［閉じる］をクリックし、［PLC I/O割付表］をもう一度開く
## Expect
PLC1 の1行目の［信号名］に「手動送り」が表示される
