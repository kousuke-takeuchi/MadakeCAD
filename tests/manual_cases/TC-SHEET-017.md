---
id: TC-SHEET-017
title: プロジェクト情報の会社名と図番が表題欄に反映される
objective: 会社名と共通の図番の変更が各シートの表題欄に反映されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/sheets/project-info
---
# Setup
- demo-conveyor.mdkproj を開いている
- すべてのシートの図番が SD-0001 である
- 「制御回路」シートを表示している

# Test
## Step
［プロジェクト］タブをクリックし、［プロジェクト情報］をクリックする
## Expect
［会社名］に「サンプル電機」、［図番］に「SD-0001」が表示される

## Step
［会社名］を「サンプル工業」、［図番］を「SD-0002」に変更し、［保存］をクリックする
## Expect
「制御回路」シートの表題欄の会社名が「サンプル工業」、図番が「SD-0002」になる

## Step
「入出力」シートのタブをクリックする
## Expect
表題欄の会社名が「サンプル工業」、図番が「SD-0002」になっている
