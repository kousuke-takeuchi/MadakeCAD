---
id: TC-API-005
title: Link APIで回路マクロを上下に反転して挿入できる
objective: /macros/apply の mirror_y で反転して挿入できることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/link-api
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- 上下が非対称な回路マクロを1つ保存していて、<マクロID> はそのIDに置き換える
- Windows PowerShell では curl を curl.exe に読み替える

# Test
## Step
curl -X POST http://127.0.0.1:9310/api/v1/macros/apply -H "Content-Type: application/json" -d '{"id":"<マクロID>","at":{"x":100,"y":100},"mirror_y":true}' を実行する
## Expect
回路が y=100 mm の横線で上下に反転した形で挿入される

## Step
アプリの画面をクリックし、元に戻す操作を1回行う
## Expect
挿入した回路がすべて削除される
