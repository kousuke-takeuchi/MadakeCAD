---
id: TC-EDIT-002
title: シンボルを移動すると配線が追従する
objective: 移動で接続が保たれることと、Alt での例外を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
L1 をドラッグして移動する
## Expect
L1 が移動し、端子に接続している配線が L1 の端子まで追従する

## Step
［元に戻す］をクリックする
## Expect
L1 と配線が元の位置に戻る

## Step
`Alt`（macOSは `Option`）キーを使いながら L1 をドラッグする
## Expect
L1 だけが移動し、配線は元の位置に残る
