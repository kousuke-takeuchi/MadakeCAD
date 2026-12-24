---
id: TC-API-001
title: GETで接続とプロジェクトを確認できる
objective: 状態の取得ができることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/link-api
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- Windows PowerShell では curl を curl.exe に読み替える

# Test
## Step
curl http://127.0.0.1:9310/api/v1 を実行する
## Expect
name が MadakeCAD Link API のJSONが返る

## Step
curl http://127.0.0.1:9310/api/v1/project を実行する
## Expect
revision、project、can_undo、can_redo を持つJSONが返り、プロジェクト名が 搬送コンベヤ制御盤 である
