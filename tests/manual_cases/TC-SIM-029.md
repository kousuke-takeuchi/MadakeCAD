---
id: TC-SIM-029
title: コイルの電圧不足と交流の電源を検証で確認する
objective: 動作電圧に届かないコイルの警告と、交流の電源が未評価になることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/simulation/electrical
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ngspice がインストールされている

# Test
## Step
リレーコイル K1 を選択し、「コイル電圧」に「48 V」と入力して［適用］をクリックする
## Expect
「コイル電圧」が「48 V」になり、右に「入力」と表示される

## Step
PB1 を押した状態にして図面を検証する
## Expect
「コイルの電圧が動作電圧に届きません。」の警告が表示される

## Step
電源を選択し、「電源の種類」で「単相交流」を選択して［適用］をクリックし、図面を検証する
## Expect
交流の電源はまだ計算できないため「未評価」である旨が表示される
