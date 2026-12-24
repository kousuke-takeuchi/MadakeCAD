---
id: TC-TERM-009
title: 内部側と外部側を入れ替えて戻せる
objective: 内外スワップの反映と解除を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/terminals/swap-sides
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
端子3の行をクリックし、［内外スワップ］をクリックする
## Expect
端子3の内部ターゲットと外部ターゲットが入れ替わり、状態に［スワップ］が表示される

## Step
［内外スワップ］をもう一度クリックする
## Expect
元の表示に戻り、［スワップ］の表示がなくなる
