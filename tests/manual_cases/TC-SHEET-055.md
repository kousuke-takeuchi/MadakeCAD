---
id: TC-SHEET-055
title: 追加したシートの表題欄にプロジェクトの会社名と図番が入る
objective: シートを追加するたびに会社名と図番を入力し直す必要がないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/add-delete-sheet
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［プロジェクト］タブの［プロジェクト情報］をクリックし、［会社名］に「サンプル電機」、［図番］に「SMP-900」と入力して、［保存］をクリックする
## Expect
図面の表題欄に、会社名と図番が表示される
## Step
図面の上のタブの［シートを追加］をクリックし、［回路図］を選択する
## Expect
追加したシートの表題欄に「サンプル電機」と「SMP-900」が表示され、品名と日付は空欄になる
## Step
もう一度［シートを追加］をクリックし、［盤レイアウト］を選択する
## Expect
追加したシートの表題欄に「サンプル電機」と「SMP-900」が表示される
## Step
［元に戻す］を1回クリックする
## Expect
盤レイアウトのシートがなくなる
