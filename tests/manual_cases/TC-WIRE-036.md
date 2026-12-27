---
id: TC-WIRE-036
title: 配線がなくなったネットの接続順の指定を解除する
objective: 配線をすべて削除しても、検証結果から指定を解除できることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/connection-order
---
# Setup
- demo-empty.mdkproj を開いている
- 3個の端子を同じネットにして、接続順を指定している
- そのネットの配線をすべて削除している

# Test
## Step
［検証］を実行し、「指定した接続順を使用していません。」の行をクリックする
## Expect
［接続順の編集］の画面が開き、［適用］はクリックできない

## Step
［図面の順に戻す］をクリックして、［適用］をクリックする
## Expect
画面が閉じる

## Step
［検証］を実行する
## Expect
接続順の警告が表示されない
