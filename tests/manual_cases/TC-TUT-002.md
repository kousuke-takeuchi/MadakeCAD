---
id: TC-TUT-002
title: リレーの自己保持回路を作成できる
objective: 自己保持回路のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/self-holding
---
# Setup
- MadakeCADを起動し、何も編集していない
- ngspiceがインストールされている

# Test
## Step
ページの手順1から5を操作する
## Expect
K1のコイルの下に、機能ラベル「運転」と、接点が2行の接点表が、重ならずに表示される。接点の上に、コイルの位置（/1.B3 の形式）が配線に重ならずに表示される

## Step
線番を付けて、検証する
## Expect
エラーと警告が表示されない

## Step
シミュレーションでPB2を操作する
## Expect
K1がコイルにより動作し、L1に電流が流れる

## Step
PB1も操作する
## Expect
K1が動作せず、L1に電流が流れない

## Step
ページのリンクから見本ファイルをダウンロードする
## Expect
02-self-holding-relay.mdkproj が保存される

## Step
［ホーム］タブの［開く...］から、ダウンロードしたファイルを開く
## Expect
完成した図面が表示される
