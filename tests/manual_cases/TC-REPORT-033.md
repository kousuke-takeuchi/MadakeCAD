---
id: TC-REPORT-033
title: ラベルだけでつながる端子が端子台チャートに出力される
objective: 配線がなくネットラベルでつながる端子が、予備端子にならないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/terminal-chart
---
# Setup
- demo-empty.mdkproj を開いている
- 回路図のシートを2枚にしている
- 1枚目に端子台(3極) TB1、2枚目に抵抗器 R1 を配置している
- TB1 の端子1の左の接続点と、R1 の右のピンに、ネットラベル「IN1」を置いている

# Test
## Step
［レポート］タブの［端子台チャート］をクリックし、［対象:］で TB1 を選択する。［出力形式:］で［CSV］を選択して chart-label.csv を生成し、開く
## Expect
端子1の行の内部側に R1:2 が出力され、端子2と端子3の行の内部側と外部側は空欄である
