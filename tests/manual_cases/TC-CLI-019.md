---
id: TC-CLI-019
title: renumberは採番済みの番号を変更しない
objective: appendでは既存の線番が残ることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake renumber を実行する
## Expect
「線番の変更はありません」で始まる行が表示される
