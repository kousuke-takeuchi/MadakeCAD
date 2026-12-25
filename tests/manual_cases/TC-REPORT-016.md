---
id: TC-REPORT-016
title: 部品表の参照記号が番号の順に並ぶ
objective: 参照記号が番号の順に並ぶことを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/reports/bom
---
# Setup
- demo-empty.mdkproj を開いている
- 型番/値が空欄の抵抗器を2個配置し、参照記号を R10、R2 の順に付けている

# Test
## Step
［レポート］タブの［部品表 (BOM)］をクリックし、［出力形式:］で［CSV］を選択して bom-order.csv を生成し、開く
## Expect
抵抗器の行の参照記号が「R2, R10」、数量が 2 と出力されている
