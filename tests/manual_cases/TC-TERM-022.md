---
id: TC-TERM-022
title: 端子番号を振り直しても付属品の位置と内外スワップが追従する
objective: 付属品と内外スワップの指定が同じ端子に残ることを確認する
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
端子台エディターが開き、X1の端子1から6の行が表示される

## Step
端子3の行をクリックし、［内外スワップ］をクリックする。［付属品］をクリックし、［行を追加］で［位置］を端子3にして［適用］をクリックする
## Expect
端子3の状態に［スワップ］が表示され、端子3の前に付属品が指定される

## Step
［自動採番］をクリックし、［開始番号］に「11」を入力して［適用］をクリックする
## Expect
端子13の状態に［スワップ］が表示され、付属品の位置が端子13になる

## Step
Ctrl+Z（macOSは Cmd+Z）を押す
## Expect
端子番号が1から6に戻り、端子3の状態に［スワップ］が表示される
