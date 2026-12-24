---
id: TC-EXPORT-004
title: シートをKiCad回路図に書き出せる
objective: 表示しているシートがKiCadの回路図に書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/export/kicad
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［読み込み/書き出し］タブをクリックする
## Expect
［KiCad回路図...］が表示される

## Step
［KiCad回路図...］をクリックし、保存先に demo.kicad_sch を指定して保存する
## Expect
指定した場所に demo.kicad_sch が作成され、ステータスバーに「書き出した内容」で始まるメッセージが表示される

## Step
作成した demo.kicad_sch を開く
## Expect
KiCadで、「制御回路」シートのシンボルと配線が表示される
