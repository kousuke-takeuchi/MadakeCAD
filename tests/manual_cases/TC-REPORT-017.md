---
id: TC-REPORT-017
title: 分岐した配線が端子から端子への2行になる
objective: 3端子の分岐が接続2件として出力されることを確認する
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
2行の内容を確認する
## Expect
R1、R2、R3 のピンがいずれかの行の From または To に出力され、どの行も From と To の両方にピンがあり、備考は空欄である
