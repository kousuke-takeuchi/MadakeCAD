---
id: TC-SYM-013
title: 近接スイッチの検出状態
objective: NPNとPNPの出力の切り替えを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/symbols/sensors-valves
---
# Setup
- demo-empty.mdkproj を開いている
- 電池、NPNの近接スイッチ、出力と電源の+の間のランプを配線している

# Test
## Step
シミュレーションを表示する
## Expect
ランプは消灯している

## Step
近接スイッチを右クリックし、［操作した状態にする］を選択する
## Expect
ランプに電流が流れる
