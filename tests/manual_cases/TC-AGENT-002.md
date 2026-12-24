---
id: TC-AGENT-002
title: 存在しないパスを指定するとCLIが未検出になる
objective: CLIの検出失敗が画面で分かることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/agent/choose-provider
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- ［プロバイダ:］が［Anthropic Claude (Claude Code CLI)］になっている

# Test
## Step
画面右上の［設定］をクリックし、［エージェント］を選択する
## Expect
［プロバイダ:］の一覧が表示される

## Step
［Claude実行ファイル:］に「/nonexistent/claude」を入力し、［適用］をクリックする
## Expect
［未検出］と［claude CLI が見つかりません］が表示される

## Step
［Claude実行ファイル:］を空にして［適用］をクリックする
## Expect
自動検出の結果が表示される
