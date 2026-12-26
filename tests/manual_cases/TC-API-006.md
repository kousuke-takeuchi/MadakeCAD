---
id: TC-API-006
title: このパソコン以外の名前を指定したリクエストは403になる
objective: 接続先の名前が 127.0.0.1、localhost 以外のリクエストを、Link APIとMCPが断ることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/link-api
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- Windows PowerShell では curl を curl.exe に読み替える

# Test
## Step
curl -i -H "Host: example.com" http://127.0.0.1:9310/api/v1/project を実行する
## Expect
状態コード 403 が返り、図面の内容は返らない

## Step
curl -i -H "Host: example.com" http://127.0.0.1:9310/mcp を実行する
## Expect
状態コード 403 が返る

## Step
curl -i http://localhost:9310/api/v1 を実行する
## Expect
状態コード 200 が返り、file に保存先と未保存の変更の有無が表示される
