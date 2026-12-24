---
id: TC-AGENT-003
title: 起動していないOllamaへの接続テストは失敗の理由を表示する
objective: 接続できない場合の案内を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/agent/choose-provider
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- Ollamaを起動していない

# Test
## Step
画面右上の［設定］をクリックし、［エージェント］を選択する
## Expect
［プロバイダ:］の一覧が表示される

## Step
［プロバイダ:］で［OpenAI互換API (Ollama含む)］を選択し、［Ollama (ローカル)］をクリックする
## Expect
［接続先URL:］が http://localhost:11434/v1 になる

## Step
［モデル:］に「demo-model」を入力して［適用］をクリックする
## Expect
［使えます］が表示される

## Step
［接続テスト］をクリックする
## Expect
「接続先へつながりませんでした。」で始まる理由が表示される
