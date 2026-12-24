---
id: TC-EXPORT-002
title: シートをPDFに書き出せる
objective: 表示しているシートだけが1ページのPDFに書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/export/pdf
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［読み込み/書き出し］タブをクリックする
## Expect
［PDF...］が表示される

## Step
［PDF...］をクリックし、保存先に demo.pdf を指定して保存する
## Expect
指定した場所に demo.pdf が作成され、ステータスバーに保存先が表示される

## Step
作成した demo.pdf を開く
## Expect
1ページで、図枠と「制御回路」シートの内容が表示される
