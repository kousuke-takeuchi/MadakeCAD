---
id: TC-REPORT-025
title: ケーブルの芯だけがつながる端子は接続図で接続済みになる
objective: ケーブルの芯だけの端子が予備扱いにならないことを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/reports/terminal-diagram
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
［レポート］タブの［端子接続図］をクリックし、［対象:］で TB1 を選択して diagram-cable.pdf を生成し、開く
## Expect
端子1は予備の表示にならず、J1:1 が描かれている
