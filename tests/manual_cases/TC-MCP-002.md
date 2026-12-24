---
id: TC-MCP-002
title: 読み取りツールでネット一覧を取得できる
objective: get_netlist が図面の内容を返すことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/mcp
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している

# Test
## Step
MCPクライアントから get_netlist を引数なしで呼び出す
## Expect
P24 と N24 を含むネットの一覧が返る
