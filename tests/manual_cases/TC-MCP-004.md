---
id: TC-MCP-004
title: MCPの編集をアプリのCtrl+Zで元に戻せる
objective: MCPの編集が画面の操作と同じ履歴に記録されることを確認する
priority: high
platforms: [windows, linux]
howto: how-to/automation/mcp
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している
- 制御回路シートを表示していて、BT2 がない

# Test
## Step
MCPクライアントから place_symbol を symbol_id=battery、x=50、y=50、reference=BT2 で呼び出す
## Expect
アプリの制御回路シートに BT2 が表示される

## Step
アプリの画面をクリックし、Ctrl+Z を入力する
## Expect
BT2 が図面から削除される
