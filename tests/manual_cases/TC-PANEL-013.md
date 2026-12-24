---
id: TC-PANEL-013
title: 盤内部品配置表をCSVに書き出せる
objective: 配置した部品が配置表のCSVに含まれることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/panel/reports
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートに K1 と F1 が配置されている

# Test
## Step
［パネル］タブの［配置表］をクリックし、［CSV］を選択して、出力先に placement.csv を指定し、［生成］をクリックする
## Expect
placement.csv が作成される

## Step
placement.csv をテキストエディターで開く
## Expect
1行目が「アイテム番号,参照記号,型番,X,Y,レール」で、K1 と F1 の行がある
