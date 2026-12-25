---
id: TC-SIM-020
title: 値の欄の電力から負荷の電流を計算できる
objective: 「24V 5W」の入力で負荷の電流が計算されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/ratings
---
# Setup
- demo-empty.mdkproj を開いている
- ［直流電源］と［ランプ］（L1）を1つずつ配置し、2本の配線で輪になるように接続している
- ngspice がインストールされている

# Test
## Step
L1 を選択し、［型番/値］に「24V 5W」を入力して［適用］をクリックする
## Expect
図面の値の表示が更新される

## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示され、「計算済み」と表示される

## Step
［すべての値を表示 (ネット電圧 …・部品電流 …)］をクリックする
## Expect
［部品電流］の L1 が 0.208 A と表示される
