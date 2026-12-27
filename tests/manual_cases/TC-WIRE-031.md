---
id: TC-WIRE-031
title: 接続がなくなったデータを削除する
objective: 配線を削除した接続のデータが残り、確認してから削除できることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/connection-data
---
# Setup
- demo-empty.mdkproj を開いている
- ［端子台 4極］を2つ配置し、1つ目の端子1と2つ目の端子1を1本の配線で接続している

# Test
## Step
配線を右クリックして［接続順の編集...］で長さ 0.55 を記録し、配線を削除して［検証］を実行する
## Expect
検証結果に「接続がないデータがあります。」の行が表示される

## Step
その行をクリックする
## Expect
［接続がなくなったデータの削除］の画面に、件数と、長さ 0.55 m の行が表示される

## Step
［削除］をクリックし、もう一度［検証］を実行する
## Expect
「接続がないデータがあります。」の行が表示されない
