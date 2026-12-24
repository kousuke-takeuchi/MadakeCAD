---
id: TC-SIM-002
title: 直流電源がないシートは計算できない
objective: 直流電源がないときのメッセージを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/run
---
# Setup
- demo-empty.mdkproj を開いている
- ngspice がインストールされている

# Test
## Step
［回路図］タブをクリックし、［シミュレーション］をクリックする
## Expect
「SPICE変換に失敗しました: 電源(battery)がありません」が表示される
