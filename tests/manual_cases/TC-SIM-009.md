---
id: TC-SIM-009
title: ヒューズの定格超過が表示される
objective: 定格を超える電流で警告が表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/ratings
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示される

## Step
［条件］の入力欄に「L1.current_a=3」を入力し、［追加］をクリックする
## Expect
［定格超過］に「がヒューズ定格 2A を超えています」で終わる sim.fuse_rating の行が表示される

## Step
その行をクリックする
## Expect
F1 が選択され、図面の中央に表示される
