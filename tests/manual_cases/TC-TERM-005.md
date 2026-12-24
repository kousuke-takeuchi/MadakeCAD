---
id: TC-TERM-005
title: 隣り合わない端子にはジャンパを掛けられない
objective: 隣り合わない端子ではジャンパ生成が無効になることを確認する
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
端子台エディターが開き、X1の端子1から6の行が表示される

## Step
端子3の行と端子5の行をクリックする
## Expect
［ジャンパ生成］が無効になっている
