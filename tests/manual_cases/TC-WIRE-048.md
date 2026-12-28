---
id: TC-WIRE-048
title: 交差部分に接続点を配置するとネットがつながる
objective: 接続点の配置、拒否、元に戻す操作を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- demo-empty.mdkproj を開いている
- 接続されないまま十字に交差する2本の配線を引いている

# Test
## Step
［接続点］をクリックし、交差部分をクリックする
## Expect
接続点が1個表示される

## Step
同じ位置をもう一度クリックする
## Expect
［この位置には接続点があります］と表示され、接続点は増えない

## Step
配線のない位置をクリックする
## Expect
［接続点は、配線の上か配線の交差部分に配置してください］と表示される

## Step
`Esc` キーを押し、元に戻すを1回実行する
## Expect
［選択］の状態になり、接続点がなくなる
