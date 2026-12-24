---
id: TC-SIM-010
title: 定格超過がないときの表示を確認できる
objective: 超過がないときのメッセージを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/simulation/ratings
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされている
- 計算ケースは［通常］を選択している

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
［シミュレーション (DC動作点)］が表示される

## Step
［定格超過］の欄を確認する
## Expect
［定格を超えた所はありません］が表示される
