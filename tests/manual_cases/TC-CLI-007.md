---
id: TC-CLI-007
title: --jsonでJSONが出力される
objective: --json を付けると結果がJSONになることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake status --json を実行する
## Expect
endpoint、api、project の項目を持つJSONが表示される
