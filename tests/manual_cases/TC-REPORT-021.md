---
id: TC-REPORT-021
title: ケーブルの芯が端子台チャートに出力される
objective: ケーブルの芯の接続先が端子台チャートに反映されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/terminal-chart
---
# Setup
- demo-empty.mdkproj を開いている
- コネクタ(3極) J1 と端子台(3極) TB1 を、重ならない位置に配置している
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している

# Test
## Step
MCPクライアントから connect_cable を {"reference":"W1","sq":0.2,"cores":["1"],"color":"red","a":{"pins":["J1.1"],"style":"single"},"b":{"pins":["TB1.1"],"style":"single"}} で呼び出す
## Expect
J1 と TB1 の間に、ケーブル W1 が描かれる

## Step
［レポート］タブの［端子台チャート］をクリックし、［出力形式:］で［CSV］を選択して chart-cable.csv を生成し、開く
## Expect
TB1 の端子1の行に J1:1 が出力され、［電線］の列に芯の線色と線径が出力されている
