---
id: TC-SIM-036
title: 安定しないリレーの状態を固定する
objective: 安定しない接点の一覧と、状態を固定する操作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/run
---
# Setup
- demo-empty.mdkproj を開いている
- 直流電源、K1 のb接点、K1 のコイルを順の輪に配線している
- ngspice がインストールされている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
「接点の状態が安定しません。」と何回目の計算結果かが表示され、K1 の行に「状態が安定しません。」が表示される

## Step
K1 の行の［図面で表示］をクリックする
## Expect
K1 が図面の中央に表示され、選択される

## Step
K1 の行の［操作した状態にする］をクリックする
## Expect
［条件］に「操作 K1」が追加され、計算し直される

## Step
［条件］の「操作 K1」の×をクリックする
## Expect
「接点の状態が安定しません。」がもう一度表示される
