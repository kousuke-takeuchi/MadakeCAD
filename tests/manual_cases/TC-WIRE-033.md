---
id: TC-WIRE-033
title: 2本の配線でできた接続の長さを図面に1回だけ表示する
objective: 接続に記録した長さが、一番長い配線の注記と電線リストに同じ値で表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/connection-data
---
# Setup
- demo-empty.mdkproj を開いている
- ［端子台 4極］を2つ配置し、1つ目の端子1と2つ目の端子1を、長さの異なる2本の配線をつないで接続している

# Test
## Step
短いほうの配線を右クリックし、［接続順の編集...］をクリックする。［長さ:］に 0.42 を入力し、［適用］をクリックする
## Expect
長いほうの配線の注記に 0.42m が1回だけ表示され、短いほうの配線の注記に長さは表示されない

## Step
［元に戻す］を1回操作する
## Expect
配線の注記に 0.42m が表示されなくなる
