---
id: TC-AGENT-014
title: 会話の履歴がプロジェクトと一緒に保存される
objective: 履歴の保存と再表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/agent/history
---
# Setup
- demo-conveyor.mdkproj を別名で保存して開いている
- ［OpenAI互換API (Ollama含む)］を選択し、［接続先URL:］を http://localhost:1/v1、［モデル:］を demo-model にして適用している

# Test
## Step
［エージェント］タブで「履歴テスト」と送信する
## Expect
接続に失敗した理由が回答の位置に表示される

## Step
プロジェクトを保存する
## Expect
同じフォルダに .chat.json ファイルが作成される

## Step
アプリを再起動してプロジェクトを開き、［履歴］をクリックする
## Expect
「履歴テスト」の会話が一覧にある

## Step
［新規会話］をクリックする
## Expect
会話の表示が空になる
