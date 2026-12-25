---
id: TC-REPORT-030
title: 電源の印につながる端に、同じ名前の印の先にある接続先が出力される
objective: 電源の印がネットラベルと同じ扱いになることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-empty.mdkproj を開いている
- 抵抗器 R1、R2 と、電源の印(値がネット名) 2個を、重ならない位置に配置している
- 電源の印は、2個とも［型番/値］に「V24」を入力している
- R1 の片側と1個目の電源の印、R2 の片側と2個目の電源の印を、それぞれ配線1本でつないでいる

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［出力形式:］で［CSV］を選択して wire-mark.csv を生成し、開く
## Expect
2行が出力され、どちらの行も From、To に R1 と R2 のピンが出力され、備考は空欄である

## Step
抵抗器 R3 と、［型番/値］が「V24」の電源の印を1個追加し、R3 の片側と追加した電源の印を配線1本でつなぐ
## Expect
3本目の配線が作成される

## Step
同じ手順で wire-mark-multi.csv を生成し、開く
## Expect
3行が出力され、どの行も接続先の一方が V24、備考が multi になっている
