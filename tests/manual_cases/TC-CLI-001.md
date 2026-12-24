---
id: TC-CLI-001
title: statusで接続と図面の概要が表示される
objective: madake status が起動中のプロジェクトの概要を表示することを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
ターミナルで madake status を実行する
## Expect
接続に http://127.0.0.1:9310/api/v1、プロジェクトに 搬送コンベヤ制御盤、シートに 3 枚 (制御回路, 入出力, 盤レイアウト) が表示される
