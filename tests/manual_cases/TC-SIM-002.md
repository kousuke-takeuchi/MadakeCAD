---
id: TC-SIM-002
title: 直流電源がない図面は計算しない
objective: 直流電源がないときの表示を確認する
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
「計算していません」と「計算できる電源がありません。」が表示され、「計算済み」は表示されない
