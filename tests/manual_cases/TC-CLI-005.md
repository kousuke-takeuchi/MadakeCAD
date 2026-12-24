---
id: TC-CLI-005
title: terminalsで端子台の一覧が表示される
objective: 端子台の参照記号、極数、ジャンパが表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake terminals を実行する
## Expect
「端子台: 1 台」と、X1、6極、1-2、制御回路 の行が表示される
