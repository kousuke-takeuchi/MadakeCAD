---
id: TC-AGENT-013
title: すべて破棄で複製シートが削除される
objective: 破棄の結果を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/agent/variants
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- 使えるプロバイダを設定している（実際に回答を受けるケース。ローカルのOllamaまたは契約済みのプロバイダを使う）
- 「制御回路」シートを表示している

# Test
## Step
画面左の［エージェント］タブをクリックする
## Expect
入力欄と［接続中］または［未接続］の表示がある

## Step
［整える］をクリックし、［バリアント数］で「2」を選択して［配線整理］をクリックする
## Expect
2つの案のシートが追加される

## Step
［すべて破棄］をクリックする
## Expect
複製シートがなくなり、「制御回路」シートは開始前の内容のままになる
