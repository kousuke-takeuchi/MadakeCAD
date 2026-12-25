---
id: TC-REPORT-027
title: 盤内配線図にケーブルの芯の行き先が出力される
objective: ケーブルの芯が盤内配線図に反映されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/reports/panel-wiring
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「入出力」シートにコネクタ(3極) J1 と J2 を配置し、「盤レイアウト」シートに J1 を配置している
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している（connect_cable の sheet_id には「入出力」シートを指定する）

# Test
## Step
MCPクライアントから connect_cable を {"reference":"W1","sq":0.2,"cores":["1"],"color":"red","a":{"pins":["J1.1"],"style":"single"},"b":{"pins":["J2.1"],"style":"single"}} で呼び出す
## Expect
ケーブル W1 が描かれる

## Step
［パネル］タブの［盤内配線図］をクリックし、［出力形式:］で［CSV］を選択して panel-cable.csv を生成し、開く
## Expect
機器 J1 の端子 1 の行に、行き先 J2:1、線色 red、線径 0.2 が出力されている
