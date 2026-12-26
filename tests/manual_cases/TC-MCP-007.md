---
id: TC-MCP-007
title: MCPで保存先と未保存の変更の有無を取得できる
objective: get_status が画面と同じ保存先と未保存の状態を返すことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/mcp
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj のコピーを開いている
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している

# Test
## Step
MCPクライアントから get_status を呼び出す
## Expect
path に開いたファイルの場所、unsaved に false が返る

## Step
画面でシンボルを1つ削除し、get_status を呼び出す
## Expect
unsaved に true が返る
