---
id: TC-SHEET-008
title: プロジェクト情報を全シートに反映できる
objective: 会社名が全シートの表題欄に反映されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/project-info
---
# Setup
- demo-conveyor.mdkproj を開いている

# Test
## Step
［プロジェクト］タブの［プロジェクト情報］をクリックする
## Expect
［会社名］に「サンプル電機」、［図番］に「SD-0001」が表示される

## Step
［会社名］を「サンプル工業」に変更して［保存］をクリックする
## Expect
表示中のシートの表題欄に「サンプル工業」と表示される

## Step
「入出力」シートのタブをクリックする
## Expect
表題欄に「サンプル工業」と表示される

## Step
［元に戻す］をクリックする
## Expect
表題欄の会社名が「サンプル電機」になる
