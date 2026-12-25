---
id: TC-WIRE-006
title: 交差しただけの配線には接続点が付かない
objective: 交差の扱いを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている
- 水平な配線を1本引いている

# Test
## Step
水平な配線を上から下へ横切る配線を引いて確定する
## Expect
交差した位置に接続点は追加されない
