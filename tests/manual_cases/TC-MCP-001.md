---
id: TC-MCP-001
title: MCPで接続してツール一覧を取得できる
objective: MCPクライアントがツールを認識することを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/mcp
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している

# Test
## Step
MCPクライアントを接続し、ツールの一覧を表示する
## Expect
get_project、place_symbol、run_verification、undo を含むツールが表示される
