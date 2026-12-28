---
id: TC-WIRE-047
title: 配線から線色と線径を取得できる
objective: ［配線から取得］の動作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-conveyor.mdkproj を開き、「制御回路」シートを表示している

# Test
## Step
現在の電線種別をクリックし、［配線から取得］をクリックする
## Expect
ステータスバーに、配線をクリックする案内が表示される

## Step
配線のない位置をクリックする
## Expect
［配線をクリックしてください］と表示され、設定は変わらない

## Step
配線を1本クリックする
## Expect
現在の電線種別の表示が、クリックした配線の線色と線径になる
