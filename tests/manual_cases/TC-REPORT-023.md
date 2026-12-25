---
id: TC-REPORT-023
title: 盤内配線図が振り直した端子番号で出力される
objective: 端子番号の振り直しが盤内配線図に反映されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/panel-wiring
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ［端子台エディタ］の［自動採番］で、X1 の端子番号を 11 から振り直している
- 「盤レイアウト」シートに X1 を配置している

# Test
## Step
［パネル］タブの［盤内配線図］をクリックし、［出力形式:］で［CSV］を選択して panel-wiring-renumber.csv を生成し、開く
## Expect
機器 X1 の行の端子が 13、14 と出力されている
