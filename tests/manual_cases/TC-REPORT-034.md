---
id: TC-REPORT-034
title: 1つの接続で線色が違う配線が検証で警告になる
objective: 線色の食い違いが電線リストと検証結果の両方に出力されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-empty.mdkproj を開いている
- 抵抗器 R1、R2 を横に並べて配置している
- R1 の右のピンから配線を1本引き、その端から R2 の左のピンまで別の配線を1本引いている
- 1本目の配線の線色を赤、2本目の配線の線色を黒にしている

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［出力形式:］で［CSV］を選択して wire-mixed.csv を生成し、開く
## Expect
データは1行で、線色の列に赤と黒の両方が「 / 」区切りで出力されている

## Step
［回路図］タブをクリックし、［検証］をクリックする
## Expect
「1つの接続の配線で線色や線径が違います。」の警告が1件表示される
