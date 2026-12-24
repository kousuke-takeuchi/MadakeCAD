---
id: TC-AGENT-009
title: 6件目の添付は件数の上限になる
objective: 件数の上限を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/agent/attach
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- PNG画像を6件用意している

# Test
## Step
画面左の［エージェント］タブをクリックする
## Expect
入力欄と［接続中］または［未接続］の表示がある

## Step
PNG画像6件をまとめて入力欄へドラッグ&ドロップする
## Expect
6件目に「添付は1回5件までです」と表示される

## Step
1件目の［添付を外す］をクリックする
## Expect
残りの5件の理由の表示がなくなる
