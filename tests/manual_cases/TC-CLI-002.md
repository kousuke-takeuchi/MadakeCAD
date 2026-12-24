---
id: TC-CLI-002
title: netlistでネットの一覧が表示される
objective: 先頭シートのネットが一覧で表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake netlist を実行する
## Expect
ネット数が表示され、表に P24 と N24 の行がある
