---
id: TC-SIM-006
title: 右クリックで断線を指定できる
objective: 電線の断線が条件になることを確認する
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
BT1 のプラス側につながる電線を右クリックする
## Expect
［ここで短絡］と［ここで断線］が表示される

## Step
［ここで断線］を選択する
## Expect
「✕ 断線 電線」の条件が表示され、断線の印が図面に表示される
