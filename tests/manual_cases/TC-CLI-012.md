---
id: TC-CLI-012
title: 端子接続図はCSVで書き出せない
objective: 使えない形式を指定するとエラーになることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/automation/cli-export
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- <デモ> は madakecad-demo フォルダの絶対パスに置き換える
- madakecad-demo フォルダに x1.csv がない

# Test
## Step
madake export terminal-diagram <デモ>/x1.csv --terminal X1 を実行する
## Expect
「CSVでは出力できません」を含むエラーが表示され、x1.csv は作成されない
