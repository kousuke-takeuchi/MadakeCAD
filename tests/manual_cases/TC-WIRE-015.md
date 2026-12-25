---
id: TC-WIRE-015
title: 電線品番凡例だけを回転しても変化しない
objective: 表だけを選択した場合の動作を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-legend
---
# Setup
- demo-empty.mdkproj を開いている
- 配線を1本引き、電線品番凡例を配置している

# Test
## Step
表を選択し、`R` キー、`X` キー、`Y` キーの順に使う
## Expect
表の位置と向きは変わらない
