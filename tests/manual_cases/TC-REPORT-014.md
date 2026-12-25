---
id: TC-REPORT-014
title: CSVの帳票をExcelで開いても文字化けしない
objective: 帳票のCSVにBOMが付くことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/index
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブの［部品表 (BOM)］をクリックし、［出力形式:］で［CSV］を選択して bom-excel.csv を生成する
## Expect
指定した場所にファイルが作成される

## Step
bom-excel.csv をExcelで開く（Excelがない場合はテキストエディターで文字コードを確認する）
## Expect
日本語の見出しが文字化けせずに表示される（文字コードはUTF-8のBOM付き）
