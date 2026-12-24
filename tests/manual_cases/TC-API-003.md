---
id: TC-API-003
title: 実行できないコマンドはエラーになる
objective: 失敗の理由と件数が返り、図面が変わらないことを確認する
priority: medium
platforms: [macos, linux]
howto: how-to/automation/link-api
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている

# Test
## Step
curl -i -X POST http://127.0.0.1:9310/api/v1/commands -H "Content-Type: application/json" -d '[{"type":"remove_sheet","sheet_id":"00000000-0000-0000-0000-000000000000"}]' を実行する
## Expect
状態コード 400 と、error、failed_command_index が 0、applied が 0 のJSONが返る
