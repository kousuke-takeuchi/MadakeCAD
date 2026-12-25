---
id: TC-REPORT-020
title: ケーブル一覧が番号の順に並ぶ
objective: ケーブルの行の順番を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/reports/cable-list
---
# Setup
- demo-empty.mdkproj を開いている
- 抵抗器を2個ずつ向かい合わせに配置し、配線を2本引いている
- ［回路図］タブの［ケーブル］で、配線ごとにケーブルを1本ずつ指定し、参照記号を W10 と W2 にしている

# Test
## Step
［レポート］タブの［ケーブル一覧］をクリックし、［出力形式:］で［CSV］を選択して cable-order.csv を生成し、開く
## Expect
W2 の行が W10 の行より前に出力されている
