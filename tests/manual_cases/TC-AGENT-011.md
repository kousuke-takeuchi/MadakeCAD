---
id: TC-AGENT-011
title: 整えるで図面が整えられ数値が回答される
objective: 整えの実行と回答を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/agent/tidy
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- 使えるプロバイダを設定している（実際に回答を受けるケース。ローカルのOllamaまたは契約済みのプロバイダを使う）
- 「制御回路」シートを表示している
- 部品を1つグリッドから外れた位置へ移動しておく

# Test
## Step
画面左の［エージェント］タブをクリックする
## Expect
入力欄と［接続中］または［未接続］の表示がある

## Step
［整える］をクリックし、［配置整理］をクリックする
## Expect
指示が送信され、エージェントが回答を始める

## Step
回答の完了を待つ
## Expect
整える前と後の数値が回答に含まれ、接続が変わっていない
