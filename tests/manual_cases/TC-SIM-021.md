---
id: TC-SIM-021
title: 値の欄の型番から定格電流が設定される
objective: 部品DBの型番の入力で定格電流が部品に設定されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/ratings
---
# Setup
- demo-empty.mdkproj を開いている
- ［直流電源］と［ランプ］（L1）を1つずつ配置し、2本の配線で輪になるように接続している
- 部品DBに同梱のサンプル部品「MDK-LAMP-24V」（定格電流 0.02 A）がある
- ngspice がインストールされている

# Test
## Step
L1 を選択し、［型番/値］に「MDK-LAMP-24V」を入力して［適用］をクリックする
## Expect
図面の値の表示が更新され、ステータスバーに「L1: 部品DBの定格を設定しました (定格電流 0.02 A)。」と表示される

## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示され、「計算済み」と表示される

## Step
［すべての値を表示 (ネット電圧 …・部品電流 …)］をクリックする
## Expect
［部品電流］の L1 が 0.020 A と表示される
