---
id: TC-REPORT-019
title: ジャンパを掛けた端子台がネットラベルの先にあると multi になる
objective: ジャンパで接続した端子が別々の接続先として数えられることを確認する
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
R1 からの配線の行で、接続先の一方が SIG、備考が multi になっている
