---
id: TC-MCP-005
title: ほかのサイトからのMCPリクエストは断られる
objective: Webページが /mcp を通して図面を操作できないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/mcp
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- ターミナルで curl を使える

# Test
## Step
ターミナルで curl -i -X POST http://127.0.0.1:9310/mcp -H "Origin: https://example.com" を実行する
## Expect
応答の1行目に 403 が表示される
