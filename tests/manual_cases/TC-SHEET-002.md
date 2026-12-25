---
id: TC-SHEET-002
title: シートを削除して元に戻せる
objective: 確認の画面を経て削除され、元に戻せることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/add-delete-sheet
---
# Setup
- demo-conveyor.mdkproj を開いている

# Test
## Step
「入出力」シートのタブをクリックし、タブの×をクリックする
## Expect
「このシートを削除しますか?(undoで戻せます)」と表示される

## Step
［Yes］（Windowsでは［はい］）をクリックする
## Expect
「入出力」シートが削除される

## Step
［元に戻す］をクリックする
## Expect
「入出力」シートが2番目に表示される
