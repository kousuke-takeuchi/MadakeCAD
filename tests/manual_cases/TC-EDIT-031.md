---
id: TC-EDIT-031
title: 元に戻せる回数が200回である
objective: 200回より多く編集したあと、元に戻せるのが新しい200回分だけであることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/undo-redo
---
# Setup
- demo-conveyor.mdkproj を開いた直後で、まだ何も編集していない
- 「制御回路」シートを表示している
- PB1 を選択している

# Test
## Step
PB1 の左端にポインターを合わせ、ステータスバーのX座標を記録する
## Expect
ステータスバーに、ポインターの位置の座標が表示される

## Step
右矢印キーを押し続け、PB1 が600 mm以上移動したら離す。PB1 の移動が止まってから、左端にポインターを合わせ、X座標を記録する（途中で縮小表示にしてもよい）
## Expect
PB1 が2.5 mmずつ右へ移動し、記録した2つのX座標の差が600 mm以上である

## Step
`Ctrl+Z`（macOSは `Cmd+Z`）を、［元に戻す］がクリックできなくなるまで繰り返す（キーを押し続けてもよい）
## Expect
PB1 が、移動し終えた位置から約500 mm（2.5 mmの200回分）左の位置で止まり、開いた直後の位置には戻らない

## Step
`Ctrl+Shift+Z`（macOSは `Cmd+Shift+Z`）を、［やり直し］がクリックできなくなるまで繰り返す（キーを押し続けてもよい）
## Expect
PB1 が、移動し終えた位置に戻る
