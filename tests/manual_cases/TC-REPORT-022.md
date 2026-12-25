---
id: TC-REPORT-022
title: クロスリファレンス表が振り直した端子番号で出力される
objective: 端子番号の振り直しがクロスリファレンス表に反映されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/xref-table
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- ［端子台エディタ］の［自動採番］で、X1 の端子番号を 11 から振り直している

# Test
## Step
［レポート］タブの［クロスリファレンス表］をクリックし、［出力形式:］で［CSV］を選択して xref-renumber.csv を生成し、開く
## Expect
接続先に X1:13、X1:14 が出力され、X1:3、X1:4 は出力されていない
