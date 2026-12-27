---
id: TC-WIRE-035
title: 端子が増えて指定した順が使えないことを確認する
objective: 使えない指定が警告になり、確認して指定し直せることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/connection-order
---
# Setup
- demo-empty.mdkproj を開いている
- 3個の端子を同じネットにして、接続順を指定している
- 同じネットに、4個目の端子を配線で接続する

# Test
## Step
［検証］を実行する
## Expect
検証結果に「指定した接続順を使用していません。」の行が表示される

## Step
検証結果の「指定した接続順を使用していません。」の行をクリックする
## Expect
［接続順の編集］の画面が開く。追加した端子の行に［追加］が表示され、順序は［図面の順］になる

## Step
［適用］をクリックして、［検証］を実行する
## Expect
接続順の警告が表示されない
