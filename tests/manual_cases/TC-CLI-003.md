---
id: TC-CLI-003
title: verifyで検証結果が表示される
objective: madake verify が全シートの検証結果を表示することを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake verify を実行する
## Expect
「検証結果: エラー 0 / 警告」で始まる行と指摘の一覧が表示され、最後の行に「電気検証: 」で始まる行が表示される
