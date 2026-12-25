---
id: TC-SHEET-005
title: コマンドでシートの順番を変更できる
objective: move_sheet でタブの順番が変わることを確認する
priority: medium
platforms: [macos, linux]
howto: how-to/sheets/organize-sheets
---
# Setup
- demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- madake project で「盤レイアウト」シートのIDを確認している

# Test
## Step
move_sheet で index を 0 にしたJSONファイルを madake exec で実行する
## Expect
「盤レイアウト」のタブが先頭になる
