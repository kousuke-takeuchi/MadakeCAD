---
id: TC-WIRE-029
title: 接続の長さと端末処理を記録する
objective: 記録した内容がプロパティと配線の長さに反映され、元に戻せることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/connection-data
---
# Setup
- demo-empty.mdkproj を開いている
- ［端子台 4極］を2つ配置し、1つ目の端子1と2つ目の端子1を1本の配線で接続している

# Test
## Step
配線を右クリックし、［接続順の編集...］をクリックする
## Expect
［接続順の編集］の画面に、接続が1行表示される

## Step
［長さ:］に 0.42 を入力し、［From の端末処理:］で［棒端子］を選択して、［適用］をクリックする
## Expect
画面が閉じ、配線のプロパティの［長さ m］が 0.42、［接続］の［端末処理］の1つ目が［棒端子］になる

## Step
［元に戻す］を1回操作する
## Expect
長さが空欄になり、［端末処理］が［なし］に戻る
