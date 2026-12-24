---
id: TC-API-002
title: POSTで編集コマンドを実行できる
objective: コマンドが画面に反映され、取り消せることを確認する
priority: high
platforms: [macos, linux]
howto: how-to/automation/link-api
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている

# Test
## Step
curl -X POST http://127.0.0.1:9310/api/v1/commands -H "Content-Type: application/json" -d '[{"type":"add_sheet","name":"予備","size":"A3","orientation":"Landscape"}]' を実行する
## Expect
revision と ops を持つJSONが返り、アプリにシート「予備」が追加される

## Step
curl -X POST http://127.0.0.1:9310/api/v1/undo を実行する
## Expect
シート「予備」が削除される
