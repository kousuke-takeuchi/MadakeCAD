---
id: TC-SIM-001
title: DC動作点を計算できる
objective: ネット電圧と部品電流が表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/run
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
［すべての値を表示 (ネット電圧 …・部品電流 …)］をクリックする
## Expect
［ネット電圧］に P24 が 24.00 V、N24 が 0.00 V と表示され、［部品電流］の一覧が表示される
