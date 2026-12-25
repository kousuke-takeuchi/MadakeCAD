---
id: TC-WIRE-001
title: 端子をクリックすると配線が確定する
objective: 確定の操作を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている
- 直流電源とランプを配置している

# Test
## Step
`W` キーを使い、直流電源の端子、ランプの端子の順にクリックする
## Expect
`Enter` キーを使わずに赤色の配線が作成され、配線の状態が続く

## Step
何もない所を2点クリックし、右クリックする
## Expect
配線が作成される
