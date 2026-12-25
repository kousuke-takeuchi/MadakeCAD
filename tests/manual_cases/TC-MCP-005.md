---
id: TC-MCP-005
title: MCPで回路マクロを左右に反転して挿入できる
objective: apply_macro の mirror_x で反転して挿入できることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/mcp
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- MCPクライアントに http://127.0.0.1:9310/mcp を登録している
- 左右が非対称な回路マクロを1つ保存している

# Test
## Step
MCPクライアントから apply_macro を macro_id=保存したマクロのID、at={x:100,y:100} で呼び出す
## Expect
回路が保存時と同じ向きで挿入される

## Step
MCPクライアントから undo を呼び出し、次に apply_macro を同じ指定に mirror_x=true を加えて呼び出す
## Expect
回路が x=100 mm の縦線で左右に反転した形で挿入され、部品のピンと配線は接続したままになる
