---
id: TC-EXPORT-005
title: KiCadに書き出せない要素が通知とステータスバーに表示される
objective: 書き出されない要素の種類と件数が通知とステータスバーに表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/export/kicad
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「盤レイアウト」シートを表示している

# Test
## Step
［読み込み/書き出し］タブをクリックし、［KiCad回路図...］をクリックして、保存先に panel.kicad_sch を指定する
## Expect
指定した場所にファイルが作成され、図面の右下に通知「一部を書き出せませんでした」が表示される。通知には「書き出せなかった要素: 」と要素の種類が表示される

## Step
画面下部のステータスバーを確認する
## Expect
「書き出せなかったもの」と、盤レイアウトの要素の種類1つとその件数が表示される
