---
id: TC-SHEET-004
title: コマンドでシート名を変更できる
objective: rename_sheet がタブに反映されることと、使えない名前がエラーになることを確認する
priority: medium
platforms: [macos, linux]
howto: how-to/sheets/organize-sheets
---
# Setup
- demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- madake project で「制御回路」シートのIDを確認している

# Test
## Step
rename_sheet で name を「主回路」にしたJSONファイルを madake exec で実行する
## Expect
タブに「主回路」と表示される

## Step
アプリで［元に戻す］をクリックする
## Expect
タブに「制御回路」と表示される

## Step
rename_sheet で name を「入出力」（ほかのシートの名前）にしたJSONファイルを madake exec で実行する
## Expect
「同じ名前のシートがあります。」というエラーが表示され、タブは「制御回路」のまま
