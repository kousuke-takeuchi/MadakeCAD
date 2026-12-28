---
id: TC-TUT-005
title: 三相電動機の直入れ始動回路を作成できる
objective: 直入れ始動のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/motor-starter
---
# Setup
- MadakeCADを起動し、何も編集していない
- ngspiceがインストールされている

# Test
## Step
ページの手順1から7を操作する
## Expect
主回路と制御回路が作成され、ケーブルW1の芯1から4が端子台と電動機の間の配線に割り当てられる

## Step
線番を付けて、検証する
## Expect
エラーが表示されず、警告は「G1: 未接続のピン: N」の1件である

## Step
シミュレーションで、PB2、PB1、F1の接点を順に操作する
## Expect
PB2の操作でK1が動作し、M1に3.80 Aの電流が流れる。PB1かF1の操作で復帰する。F1の操作でL2に電流が流れる

## Step
ページのリンクから見本ファイルをダウンロードし、［開く...］で開く
## Expect
完成した図面が表示される
