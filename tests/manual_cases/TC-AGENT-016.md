---
id: TC-AGENT-016
title: 停止で回答が中断し編集は残る
objective: 停止の動作を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/agent/stop
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- 使えるプロバイダを設定している（実際に回答を受けるケース。ローカルのOllamaまたは契約済みのプロバイダを使う）

# Test
## Step
画面左の［エージェント］タブをクリックする
## Expect
入力欄と［接続中］または［未接続］の表示がある

## Step
「制御回路シートの空いた場所にランプを10個追加して」と送信し、図面に1個目が現れたら［停止］をクリックする
## Expect
「キャンセルされました」と表示される

## Step
図面を確認する
## Expect
停止までに追加されたランプが残っている
