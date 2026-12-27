---
id: TC-WIRE-030
title: 0以下の長さは適用できない
objective: 不正な値を入力したときに、適用できないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/connection-data
---
# Setup
- demo-empty.mdkproj を開いている
- ［端子台 4極］を2つ配置し、1つ目の端子1と2つ目の端子1を1本の配線で接続している

# Test
## Step
配線を右クリックし、［接続順の編集...］をクリックする。［長さ:］に -1 を入力する
## Expect
「0 より大きい数値を入力してください。」が表示され、［適用］をクリックできない

## Step
［キャンセル］をクリックする
## Expect
画面が閉じ、配線は変わらない
