---
id: TC-EXPORT-003
title: シートをDXFに書き出せる
objective: 表示しているシートがDXFに書き出され、内訳がログに表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/export/dxf
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［読み込み/書き出し］タブをクリックする
## Expect
［DXF］が表示される

## Step
［DXF］をクリックし、保存先に demo.dxf を指定して保存する
## Expect
指定した場所に demo.dxf が作成され、ログに保存先が表示される

## Step
作成した demo.dxf を開く
## Expect
DXFを読めるCADで、「制御回路」シートの配線とシンボルが表示される
