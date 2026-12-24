---
id: TC-REPORT-004
title: 端子接続図はCSVで書き出せない
objective: 端子接続図のCSV出力が理由の表示とともに拒否されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/terminal-diagram
---
# Setup
- アプリを起動し、demo-conveyor.mdkproj を開いている
- ターミナルで madake コマンドを実行できる

# Test
## Step
ターミナルで madake export terminal-diagram ~/madakecad-demo/X1.csv を実行する
## Expect
「端子接続図」はCSVでは出力できないという内容のメッセージが表示され、ファイルは作成されない
