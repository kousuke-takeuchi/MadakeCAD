---
id: TC-API-004
title: SSEで変更の通知を受信できる
objective: 接続後の変更が通知されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/link-api
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- Windows PowerShell では curl を curl.exe に読み替える

# Test
## Step
1つ目のターミナルで curl -N http://127.0.0.1:9310/api/v1/events を実行する
## Expect
接続したまま待機する

## Step
2つ目のターミナルで madake renumber --mode renumber --start 201 を実行する
## Expect
1つ目のターミナルに event: patch と、revision を含むデータが表示される

## Step
2つ目のターミナルで madake undo を実行する
## Expect
1つ目のターミナルに次の patch が表示される
