---
id: TC-SHEET-006
title: コマンドでシートを複製できる
objective: duplicate_sheet で直後に複製されることを確認する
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
name を指定しない duplicate_sheet のJSONファイルを madake exec で実行する
## Expect
「制御回路 (2)」が「制御回路」の直後に追加される

## Step
「制御回路 (2)」シートの参照記号を確認する
## Expect
「制御回路」シートと異なる番号の参照記号が表示される

## Step
アプリで［元に戻す］をクリックする
## Expect
複製したシートがなくなる
