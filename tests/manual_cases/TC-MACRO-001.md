---
id: TC-MACRO-001
title: 選択した回路をマクロとして保存できる
objective: 選択した回路がマクロの一覧に追加されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/macros/save
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
PB1、PB2、K1 のコイルと a接点をドラッグで囲んで選択し、［回路図］タブの［マクロとして保存］をクリックする
## Expect
［回路マクロとして保存］の画面が表示され、選択範囲のプレビューが表示される

## Step
［名前］に「保存確認回路」、［カテゴリ］に「デモ」と入力し、［保存］をクリックする
## Expect
画面が閉じる

## Step
［部品挿入］をクリックし、［マクロ］タブを選択する
## Expect
「保存確認回路」が表示される
