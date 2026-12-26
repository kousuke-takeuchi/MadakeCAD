---
id: TC-WIRE-017
title: 線番はネットのすべての配線に付く
objective: 1本の配線に入力した線番が、ネット全体に表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-numbers
---
# Setup
- demo-empty.mdkproj を開いている
- 端と端がつながる2本の配線を引いている

# Test
## Step
1本目の配線をクリックし、［プロパティ］の［線番］に 10 を入力して［適用］をクリックする
## Expect
図面に線番 10 が1か所表示される

## Step
2本目の配線をクリックする
## Expect
［プロパティ］の［線番］に 10 が表示される

## Step
2本目の配線の端に、3本目の配線をつないで引き、3本目の配線をクリックする
## Expect
［プロパティ］の［線番］に 10 が表示される
