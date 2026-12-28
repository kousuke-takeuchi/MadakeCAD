---
id: TC-SIM-039
title: 計算していない部品を理由ごとに確認する
objective: 理由のまとまりと対処の表示を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/not-calculated
---
# Setup
- demo-empty.mdkproj を開いている
- 直流電源（DC24V）を配置し、「P」と「N」のネットラベルを付けている
- 配線していないランプを4つ、値のないランプを「P」と「N」につないで1つ配置している
- ngspice がインストールされている

# Test
## Step
［シミュレーション］を実行し、［計算していない部品］をクリックする
## Expect
「計算できる電源につながっていないため (4)」が閉じて表示され、「電流も消費電力も未入力のため (1)」が開いて表示される

## Step
「計算できる電源につながっていないため (4)」をクリックする
## Expect
4つのランプと「電源までの配線を確認してください。」が表示される
