---
id: TC-AGENT-010
title: OpenAI互換APIではPDFを送信できない
objective: 読めない形式の注意を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/agent/attach
---
# Setup
- demo-conveyor.mdkproj を開いている
- 表示言語を日本語にしている
- ［OpenAI互換API (Ollama含む)］を選択している
- PDFファイル spec.pdf を用意している

# Test
## Step
画面左の［エージェント］タブをクリックする
## Expect
入力欄と［接続中］または［未接続］の表示がある

## Step
spec.pdf を入力欄へドラッグ&ドロップし、「確認して」と入力する
## Expect
「選んだモデル (OpenAI互換) はPDFを読めません。画像だけ送るか、モデルを替えてください」が表示され、送信できない
