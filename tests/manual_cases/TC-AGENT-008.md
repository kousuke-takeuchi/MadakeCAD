---
id: TC-AGENT-008
title: 添付できない種類のファイルは送信できない
objective: 種類の制限を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/agent/attach
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- テキストファイル memo.txt を用意している

# Test
## Step
画面左の［エージェント］タブをクリックする
## Expect
入力欄と［接続中］または［未接続］の表示がある

## Step
入力欄に「確認して」と入力し、memo.txt を入力欄へドラッグ&ドロップする
## Expect
赤い表示になり「画像 (PNG/JPEG/GIF/WebP)・PDF・Excel (.xlsx)・CSVだけ添付できます」を含む理由が表示される

## Step
送信のボタンを確認する
## Expect
送信できない

## Step
［添付を外す］をクリックする
## Expect
添付の表示がなくなり、送信できる状態になる
