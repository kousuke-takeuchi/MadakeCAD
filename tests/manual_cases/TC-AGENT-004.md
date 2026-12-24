---
id: TC-AGENT-004
title: 保存したAPIキーは伏せ字になり削除できる
objective: キーが画面に残らないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/agent/set-credentials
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
［プロバイダ:］で［Anthropic Claude (APIキー)］を選択し、［APIキー:］にテスト用の文字列を入力する
## Expect
［保存］がクリックできる

## Step
［保存］をクリックする
## Expect
伏せ字だけが表示され、入力した文字列は表示されない。［キー保存済み］が表示される

## Step
［削除］をクリックする
## Expect
入力欄に戻り、［キー未設定］が表示される
