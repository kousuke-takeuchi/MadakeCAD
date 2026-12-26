---
id: TC-SIM-004
title: 属性の置き換えを条件にできる
objective: 入力した条件がケースに追加され、再計算されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/conditions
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
「L1.current_a=3」の条件が表示され、見出しの［ケース 1］が選択された状態になる

## Step
条件の右の×をクリックする
## Expect
「L1.current_a=3」の条件がなくなる
