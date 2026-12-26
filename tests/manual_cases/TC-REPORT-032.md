---
id: TC-REPORT-032
title: 接続に使わない配線が loop と none で出力される
objective: 2本目の配線と、相手の端子がない配線が電線リストから抜けないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-empty.mdkproj を開いている
- 抵抗器 R1、R2、R3 を、重ならない位置に配置している
- R1 の右のピンと R2 の左のピンを配線1本でつないでいる
- 同じ2つのピンを、別の経路を通る配線でもう1本つないでいる
- R3 の右のピンから配線を1本引き、端にネットラベル「OPEN」を置いている

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［出力形式:］で［CSV］を選択して wire-open.csv を生成し、開く
## Expect
データは3行である

## Step
R1 と R2 の行を確認する
## Expect
備考が空欄の行が1行、備考が loop の行が1行ある

## Step
R3 の行を確認する
## Expect
From、To が OPEN と R3:2 で、備考が none である
