---
id: TC-TUT-008
title: スターデルタ始動の回路を作成できる
objective: スターデルタ始動のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/star-delta
---
# Setup
- MadakeCADを起動し、何も編集していない
- ngspiceがインストールされている

# Test
## Step
ページの手順1から5を操作する
## Expect
エラーが表示されず、警告は「G1: 未接続のピン: N」の1件になる

## Step
ページの手順6でK1の接点とK4の接点、PB1を順に操作する
## Expect
K1だけの操作ではK3、K4の操作を追加するとK2のコイルに電流が流れる。PB1の操作を追加すると、どのコイルにも電流が流れない

## Step
ページの手順7と8を操作する
## Expect
From-To電線リストの線番15、16、17が、K2とF1の間、F1とM1の間の接続になる

## Step
ページのリンクから見本ファイルをダウンロードし、［開く...］で開く
## Expect
完成した図面が表示される
