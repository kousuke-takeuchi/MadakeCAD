---
id: TC-WIRE-024
title: 右クリックで線番を確定し、解除する
objective: 配線の右クリックメニューと F2 キーの動きを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-numbers
---
# Setup
- demo-empty.mdkproj を開いている
- 配線を1本引き、線番を 5 にしている
- シミュレーションの画面を閉じている

# Test
## Step
配線を右クリックする
## Expect
［線番の変更］、［線番を確定］、［線番の確定を解除］、［線番の自動採番...］が表示され、［線番の確定を解除］は選択できない

## Step
［線番を確定］を選択する
## Expect
［プロパティ］の線番の横に「確定」が表示される

## Step
配線を右クリックし、［線番の確定を解除］を選択する
## Expect
状態が「手動」になる

## Step
配線を選択して `F2` キーを押す
## Expect
［線番］の欄が入力できる状態になる
