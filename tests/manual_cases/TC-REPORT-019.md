---
id: TC-REPORT-019
title: 端子台のジャンパは電線リストの行にならない
objective: ジャンパが配線として出力されず、配線の接続先が端子台の端子になることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-empty.mdkproj を開いている
- 抵抗器 R1 と端子台(3極) TB1 を配置している
- R1 の片側と、TB1 の端子1の片側から、それぞれ配線を1本引き、端にネットラベル「SIG」を置いている
- TB1 の端子1と端子2の間にジャンパを掛けている

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［出力形式:］で［CSV］を選択して wire-jumper.csv を生成し、開く
## Expect
データは1行で、From、To が R1 のピンと TB1:1、備考が空欄である。TB1:1 と TB1:2 を結ぶ行はない
