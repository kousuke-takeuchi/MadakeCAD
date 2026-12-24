---
id: TC-PLC-004
title: 開始アドレスから8進で自動採番できる
objective: 開始アドレスから順にアドレスが入力されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/plc/address-fill
---
# Setup
- demo-conveyor.mdkproj を開いている
- PLC I/O割付表で三菱形式の入力モジュール PLC1（8点）を選択している

# Test
## Step
［開始アドレス:］に「X10」と入力し、［自動採番で埋める］をクリックする
## Expect
1行目から順に X10、X11、X12、X13、X14、X15、X16、X17 が表示される
