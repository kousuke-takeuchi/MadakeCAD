---
id: TC-AGENT-019
title: WindowsでインストーラーのClaude Code CLIが自動で検出される
objective: パスを指定しなくても、CLIが検出されることを確認する
priority: medium
platforms: [windows]
howto: how-to/agent/choose-provider
---
# Setup
- %USERPROFILE%\.local\bin に claude.exe がインストールされている
- ［エージェント設定］の［Claude実行ファイル:］が空欄になっている
- demo-conveyor.mdkproj を開いている

# Test
## Step
設定の画面を開き、エージェントのプロバイダに［Anthropic Claude (Claude Code CLI)］を選択して、［再検出］をクリックする
## Expect
［検出済み］と表示される
