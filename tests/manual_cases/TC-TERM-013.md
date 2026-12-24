---
id: TC-TERM-013
title: 結線がある段は解除できない
objective: 結線がある段を減らす操作が拒否されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/terminals/multi-level
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- X1 を2段にし、b段の端子に配線を接続している

# Test
## Step
［レポート］タブをクリックし、［端子台エディタ］をクリックする
## Expect
端子台エディターが開き、X1の端子1a、1bから6a、6bまでの行が表示される

## Step
［多段生成］をクリックし、［段数］を「1」にする
## Expect
結線がある段は解除できないという表示が出て、［適用］が無効になる
