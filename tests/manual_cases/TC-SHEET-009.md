---
id: TC-SHEET-009
title: コマンドで1枚のシートの表題欄を設定できる
objective: set_title_block が指定したシートだけに反映されることを確認する
priority: medium
platforms: [macos, linux]
howto: how-to/sheets/project-info
---
# Setup
- demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- madake project で「制御回路」シートのIDを確認している

# Test
## Step
title を「主回路」にした set_title_block のJSONファイルを madake exec で実行する
## Expect
「制御回路」シートの品名の欄に「主回路」と表示される

## Step
「入出力」シートのタブをクリックする
## Expect
品名の欄に「主回路」と表示されない
