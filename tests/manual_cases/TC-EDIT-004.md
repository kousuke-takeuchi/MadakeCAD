---
id: TC-EDIT-004
title: 選択した要素を回転、反転する
objective: R、X、Y キーの動作を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/select-move-delete
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- 配線が接続している PB1 を選択している

# Test
## Step
`R` キーを使う
## Expect
PB1 が90度回転し、配線は回転後の端子に接続している

## Step
［元に戻す］を1回クリックする
## Expect
PB1 と配線が回転前の状態に戻る

## Step
PB1 を選択し、`X` キーを使う
## Expect
PB1 が左右に反転する

## Step
`Y` キーを使う
## Expect
PB1 が上下に反転する
