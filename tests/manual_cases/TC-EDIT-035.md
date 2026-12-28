---
id: TC-EDIT-035
title: ボタンと一覧で倍率を変更する
objective: 表示の操作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/zoom-pan
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
ステータスバーの倍率の表示をクリックして、［200%］を選択する
## Expect
画面の中央を保って拡大し、倍率の表示が200%になる

## Step
［表示］タブの［100%］をクリックする
## Expect
倍率の表示が100%になる

## Step
ステータスバーの［拡大］と［縮小］を1回ずつクリックする
## Expect
倍率が大きくなり、続けて小さくなる

## Step
シンボルを1つ選択して、［選択範囲を表示］をクリックする
## Expect
選択したシンボルが画面の中央に大きく表示される

## Step
［全体表示］をクリックする
## Expect
用紙全体が表示される
