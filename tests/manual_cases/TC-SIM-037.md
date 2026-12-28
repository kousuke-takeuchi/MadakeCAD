---
id: TC-SIM-037
title: 負荷の電圧降下と区間の内訳を確認する
objective: 限度を超える負荷の表示と内訳を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/voltage-drop
---
# Setup
- demo-empty.mdkproj を開いている
- 直流電源（DC24V）とランプ L1（値「24V 24W」）を2本の電線で回路にしている
- 2本の電線の［長さ m］を 30、線径を 0.75 sq にしている
- ngspice がインストールされている

# Test
## Step
［シミュレーション］を実行し、［電圧降下］をクリックする
## Expect
L1 の行に電源電圧、負荷の電圧、電圧降下、割合と「限度 3 % を超えています。」が表示され、見出しに「限度超過 1」が表示される

## Step
L1 の行をクリックする
## Expect
2つの区間の電線、長さ 30.0 m、電圧降下と「合計 (往復)」が表示され、配線が強調される

## Step
一覧の上の［電気の設定...］をクリックする
## Expect
電気の設定の画面が表示される。確認したら［キャンセル］をクリックする

## Step
［検証］を実行する
## Expect
L1 の電圧降下の指摘の値が、一覧の電圧降下と同じになる
