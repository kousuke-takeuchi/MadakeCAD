---
id: TC-REPORT-026
title: ケーブルの芯が電線リストに1行で出力される
objective: ケーブルの芯の行が端から端まで出力されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-empty.mdkproj を開いている
- コネクタ(3極) J1 と端子台(3極) TB1 を、重ならない位置に配置している
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している

# Test
## Step
MCPクライアントから connect_cable を {"reference":"W1","sq":0.2,"cores":["1"],"color":"red","a":{"pins":["J1.1"],"style":"single"},"b":{"pins":["TB1.1"],"style":"single"}} で呼び出す
## Expect
ケーブル W1 が描かれる

## Step
［レポート］タブの［From-To電線リスト］をクリックし、［出力形式:］で［CSV］を選択して wire-cable.csv を生成し、開く
## Expect
From、To が J1:1 と TB1:1、ケーブル芯が W1/1 の行が1行出力されている
