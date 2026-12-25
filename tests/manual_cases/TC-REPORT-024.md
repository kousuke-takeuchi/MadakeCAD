---
id: TC-REPORT-024
title: 端子を通る1本の配線が内部側と外部側に分かれる
objective: 端子の左右を通る配線の出力を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/terminal-chart
---
# Setup
- demo-empty.mdkproj を開いている
- 端子台(3極) TB1 と、その左に抵抗器 R1、右に抵抗器 R2 を配置している
- R1 から R2 へ、TB1 の端子1の左右の接続点を通る配線を1本引いている

# Test
## Step
［レポート］タブの［端子台チャート］をクリックし、［出力形式:］で［CSV］を選択して chart-through.csv を生成し、開く
## Expect
端子1の行の内部側に R1 のピン、外部側に R2 のピンだけが出力されている
