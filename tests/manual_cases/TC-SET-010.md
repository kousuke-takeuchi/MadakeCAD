---
id: TC-SET-010
title: 電気の設定を変更する
objective: 電気の設定の入力、表の表示、適用、元に戻す操作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/settings/electrical
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［プロジェクト］タブの［電気の設定...］をクリックする
## Expect
［低減係数:］が 1、［電圧降下の限度:］が 3、［既定の電源電圧:］が 24 になり、［適用］と［初期値に戻す］は操作できない

## Step
［表の値を表示］をクリックする
## Expect
同じ画面に線径と許容電流の表が表示される

## Step
［低減係数:］に 1.2 を入力する
## Expect
入力の範囲を示す文が表示され、［適用］は操作できない

## Step
［低減係数:］に 0.7 を入力し、［適用］をクリックしてから、同じ画面を開き直す
## Expect
［低減係数:］が 0.7 になる

## Step
画面を閉じ、［元に戻す］を1回操作してから、同じ画面を開き直す
## Expect
［低減係数:］が 1 に戻る
