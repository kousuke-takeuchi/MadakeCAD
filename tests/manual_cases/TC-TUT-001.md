---
id: TC-TUT-001
title: 押しボタンと表示灯の回路を作成できる
objective: ANDとORの回路のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/push-button-lamp
---
# Setup
- MadakeCADを起動し、何も編集していない
- ngspiceがインストールされている

# Test
## Step
ページの手順1から5を操作する
## Expect
PS1、PB1からPB4、L1、L2と配線が、完成図と同じ接続になる。端子以外の終点で `Enter` キーを押すと、配線が確定する

## Step
線番を付けて、検証する
## Expect
線番が表示され、エラーと警告が表示されない

## Step
シミュレーションでPB1だけを操作する
## Expect
L1に電流が流れない

## Step
PB2も操作する
## Expect
L1に電流が流れる

## Step
PB1とPB2の操作を解除し、PB4を操作する
## Expect
L2に電流が流れる

## Step
ページのリンクから見本ファイルをダウンロードする
## Expect
01-push-button-lamp.mdkproj が保存される

## Step
［ホーム］タブの［開く...］から、ダウンロードしたファイルを開く
## Expect
完成した図面が表示される
