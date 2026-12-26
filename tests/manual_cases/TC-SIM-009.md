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
［条件］の入力欄に「操作 PB1」を入力し、［追加］をクリックする
## Expect
「操作 PB1」と「K1 (コイルにより動作)」が表示される

## Step
［条件］の入力欄に「F1.rating_a=2」を入力し、［追加］をクリックする
## Expect
「F1.rating_a=2」の条件が表示される

## Step
［条件］の入力欄に「L1.current_a=3」を入力し、［追加］をクリックする
## Expect
F1 の行の［定格］が「2 A」になり、［判定］に「電流がヒューズ定格を超えています。」と「がヒューズ定格 2A を超えています」で終わる文が表示される

## Step
その行をクリックする
## Expect
F1 が選択され、図面の中央に表示される
