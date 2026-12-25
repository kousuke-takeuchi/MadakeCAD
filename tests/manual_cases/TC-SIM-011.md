---
id: TC-SIM-011
title: コマンドラインで条件を指定して計算できる
objective: madake sim の出力を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/simulation/command-line
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドを実行できる
- ngspice がインストールされている

# Test
## Step
ターミナルで madake sim --operate PB1 --set F1.rating_a=2 --set L1.current_a=3 を実行する
## Expect
「DC動作点 (電源 24V)」「ネット電圧:」「定格超過:」が表示され、sim.fuse_rating の行がある。続けて「操作した機器:」と「計算の前提:」が表示される
