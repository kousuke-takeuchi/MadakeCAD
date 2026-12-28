---
id: TC-TERM-005
title: 離れた端子にジャンパを掛けられる
objective: 隣り合わない端子どうしもジャンパで接続できることを確認する
priority: medium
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
端子3の行、端子5の行の順にクリックし、［ジャンパ生成］をクリックし、［作成］をクリックする
## Expect
端子3、5の［ジャンパ］列に「3-5 バー」が表示される
