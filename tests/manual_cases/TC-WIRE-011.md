---
id: TC-WIRE-011
title: ケーブルの線を移動しても芯線の割り当ては変わらない
objective: 移動後の割り当てを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/cable
---
# Setup
- demo-empty.mdkproj を開いている
- 平行な配線を2本引き、横切るケーブルを1つ指定している

# Test
## Step
ケーブルの線を、配線と重ならない位置へドラッグする
## Expect
ケーブルの線が移動し、［芯線割当］の内容は変わらない
