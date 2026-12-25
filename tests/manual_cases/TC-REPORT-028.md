---
id: TC-REPORT-028
title: PLC I/Oレポートにケーブルの反対側の接続先が出力される
objective: ケーブルで接続した点の接続先を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/reports/plc-io
---
# Setup
- demo-conveyor.mdkproj を開いている
- PLC1 のI/O割付表に3行を登録している（3行目のアドレスは X2）
- 「入出力」シートにコネクタ(3極) J1 と、PLC1 の点3には何も接続していない
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している（connect_cable の sheet_id には「入出力」シートを指定する）

# Test
## Step
MCPクライアントから connect_cable を {"reference":"W1","sq":0.2,"cores":["1"],"color":"red","a":{"pins":["PLC1.3"],"style":"single"},"b":{"pins":["J1.1"],"style":"single"}} で呼び出す
## Expect
ケーブル W1 が描かれる

## Step
［レポート］タブの［PLC I/Oレポート］をクリックし、［出力形式:］で［CSV］を選択して plc-cable.csv を生成し、開く
## Expect
PLC1 の3番目の点の行の接続先に J1:1 が出力されている
