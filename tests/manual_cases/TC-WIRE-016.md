---
id: TC-WIRE-016
title: 配線と一緒に回転しても凡例の向きは変わらない
objective: 複数選択時の表の動きを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-legend
---
# Setup
- demo-empty.mdkproj を開いている
- 配線を1本引き、電線品番凡例を配置している

# Test
## Step
`Ctrl+A`（macOSは `Cmd+A`）を使い、`R` キーを使う
## Expect
配線は回転し、表は位置だけが変わって文字は横向きのままになる
