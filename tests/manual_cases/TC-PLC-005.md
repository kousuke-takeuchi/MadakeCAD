---
id: TC-PLC-005
title: 形式が合わない開始アドレスは先頭から採番される
objective: 三菱形式で使えないアドレスを入力した場合の動作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/plc/address-fill
---
# Setup
- demo-conveyor.mdkproj を開いている
- PLC I/O割付表で三菱形式の入力モジュール PLC1（8点）を選択している

# Test
## Step
［開始アドレス:］に「X8」と入力し、［自動採番で埋める］をクリックする
## Expect
1行目に X0、8行目に X7 が表示される
