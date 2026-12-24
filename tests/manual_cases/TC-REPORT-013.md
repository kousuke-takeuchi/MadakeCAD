---
id: TC-REPORT-013
title: 表紙と帳票を外してシートだけをPDFにできる
objective: 選択を外した表紙と帳票がPDFに含まれないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/pdf-book
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［PDF一括］をクリックする
## Expect
PDF一括の画面が開く

## Step
［表紙を付ける］と、すべての帳票の選択を外す
## Expect
どの項目も選択されていない

## Step
［参照...］で保存先に sheets.pdf を指定し、［出力］をクリックして、作成した sheets.pdf を開く
## Expect
3ページで、「制御回路」「入出力」「盤レイアウト」のシートだけが表示される
