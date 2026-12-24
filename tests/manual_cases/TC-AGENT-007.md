---
id: TC-AGENT-007
title: 図面から追加で選択中の部品が入力欄に入る
objective: 対象の指定が入力欄に追加されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/agent/ask
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- 「制御回路」シートを表示している

# Test
## Step
図面でK1のコイルを選択し、画面左の［エージェント］タブをクリックする
## Expect
K1が選択されたままになる

## Step
［コンテキストに追加］をクリックし、［図面から追加... (シート/選択範囲)］をクリックする
## Expect
入力欄に「[図面コンテキスト: 制御回路 / 選択: K1]」が追加される

## Step
入力欄の末尾で`Enter`キーを使う
## Expect
送信されず改行される
