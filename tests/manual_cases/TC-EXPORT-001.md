---
id: TC-EXPORT-001
title: シートをSVGに書き出せる
objective: 表示しているシートがSVGに書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/export/svg
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［読み込み/書き出し］タブをクリックする
## Expect
［SVG...］が表示される

## Step
［SVG...］をクリックし、保存先に demo.svg を指定して保存する
## Expect
指定した場所に demo.svg が作成され、ステータスバーに保存先が表示される

## Step
作成した demo.svg を開く
## Expect
図枠、表題欄、「制御回路」シートのシンボルと配線が表示される
