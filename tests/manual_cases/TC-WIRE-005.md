---
id: TC-WIRE-005
title: 配線の途中で終えると接続点が追加される
objective: 接続点の自動追加を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている
- 水平な配線を1本引いている

# Test
## Step
水平な配線の下の点をクリックし、水平な配線の途中をクリックして `Enter` キーを使う
## Expect
重なった位置に接続点が追加される

## Step
［元に戻す］を1回クリックする
## Expect
追加した配線と接続点の両方がなくなる
