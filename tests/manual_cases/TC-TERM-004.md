---
id: TC-TERM-004
title: 隣り合う端子にジャンパを掛けて外せる
objective: ジャンパの追加と削除が表と図面に反映されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/jumpers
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
端子5の行、端子6の行の順にクリックし、［ジャンパ生成］をクリックし、［作成］をクリックする
## Expect
端子5、6の［ジャンパ］列に「5-6 バー」が表示される

## Step
端子5の行をクリックし、［ジャンパ削除］をクリックする
## Expect
端子5、6の［ジャンパ］列が空欄になる
