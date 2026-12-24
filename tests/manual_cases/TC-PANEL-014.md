---
id: TC-PANEL-014
title: 盤内配線図をCSVに書き出せる
objective: 配置した部品の配線が端子ごとに書き出されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/panel/reports
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートに K1 と F1 が配置されている

# Test
## Step
［パネル］タブの［盤内配線図］をクリックし、［CSV］を選択して、出力先に wiring.csv を指定し、［生成］をクリックする
## Expect
wiring.csv が作成される

## Step
wiring.csv をテキストエディターで開く
## Expect
1行目が「盤,機器,型番,端子,線番,行き先,線色,線径sq」で、K1 と F1 の行がある
