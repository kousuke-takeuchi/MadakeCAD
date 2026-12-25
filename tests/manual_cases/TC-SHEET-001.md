---
id: TC-SHEET-001
title: タブの追加ボタンからシートを追加できる
objective: 種類を選択してシートを追加でき、用紙が引き継がれることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/add-delete-sheet
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
タブの右の［シートを追加］をクリックし、［盤レイアウト］を選択する
## Expect
最後尾に Panel で始まる名前のシートが追加されて表示される。右端に「シート種別: 盤レイアウト」と表示される

## Step
［プロジェクト マネージャー］の詳細を確認する
## Expect
用紙が A3 横 と表示される

## Step
［元に戻す］をクリックする
## Expect
追加したシートがなくなる
