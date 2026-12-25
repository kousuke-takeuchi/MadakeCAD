---
id: TC-REPORT-018
title: ネットラベルの先が別のシートにある接続先を出力する
objective: シートをまたぐネットラベルの接続先と線番欄を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-empty.mdkproj を開いている
- 回路図のシートを2枚にしている
- 1枚目に抵抗器 R1、2枚目に抵抗器 R2 を配置している
- R1、R2 からそれぞれ配線を1本引き、端にネットラベル「SIG」を置いている
- 線番は付けていない

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［出力形式:］で［CSV］を選択して wire-label.csv を生成し、開く
## Expect
2行が出力されている

## Step
2行の内容を確認する
## Expect
どちらの行も From、To に R1 と R2 のピンが出力され、備考は空欄、線番は SIG である
