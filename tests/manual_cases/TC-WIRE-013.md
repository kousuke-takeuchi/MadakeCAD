---
id: TC-WIRE-013
title: 配線だけを移動してもケーブルの線は追従しない
objective: 配線を移動した場合の動作を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/wiring/cable
---
# Setup
- demo-empty.mdkproj を開いている
- 平行な配線を2本引き、横切るケーブルを1つ指定している

# Test
## Step
配線を1本選択してドラッグする
## Expect
ケーブルの線の位置は変わらない
