---
id: TC-AGENT-001
title: キー未設定のプロバイダは未設定と表示される
objective: APIキーがない状態が画面で分かることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/agent/choose-provider
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- APIキーを保存していない
- 環境変数 ANTHROPIC_API_KEY、OPENAI_API_KEY、GEMINI_API_KEY を設定していない

# Test
## Step
画面右上の［設定］をクリックし、［エージェント］を選択する
## Expect
［プロバイダ:］の一覧が表示される

## Step
［プロバイダ:］で［Anthropic Claude (APIキー)］を選択する
## Expect
［キー未設定］が表示され、［接続テスト］がクリックできない

## Step
［プロバイダ:］で［Google Gemini (APIキー)］を選択する
## Expect
［設定が必要］が表示され、［接続テスト］がクリックできない
