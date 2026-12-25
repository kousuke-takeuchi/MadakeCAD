---
id: TC-REPORT-017
title: 別の配線の途中につながる端に、一番近い接続先と branch が出力される
objective: 分岐した配線の接続先と備考を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-empty.mdkproj を開いている
- 抵抗器 R1、R2、R3 を配置している
- R1 と R2 を1本の配線でつないでいる
- その配線の R1 に近い位置の接続点から R3 へ、配線を1本引いている

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［出力形式:］で［CSV］を選択して wire-branch.csv を生成し、開く
## Expect
2行が出力されている

## Step
分岐した配線の行を確認する
## Expect
From、To に R1 と R3 のピンが出力され、備考が branch になっている

## Step
R1 と R2 をつなぐ配線の行を確認する
## Expect
From、To に R1 と R2 のピンが出力され、備考は空欄である
