---
id: TC-REPORT-008
title: クロスリファレンス表をCSVに書き出せる
objective: クロスリファレンス表がCSVで書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/xref-table
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［クロスリファレンス表］をクリックする
## Expect
［帳票の生成］の画面が開き、［帳票:］に［クロスリファレンス表］が選択されている

## Step
［出力形式:］で［CSV］を選択し、［参照...］で保存先に xref.csv を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックする
## Expect
画面が閉じ、指定した場所にファイルが作成される

## Step
作成した xref.csv を開く
## Expect
見出し行に ネット,線番,接続先,シート,所在 が並び、ネット P24 と N24 の行が出力されている。接続先は「参照記号:ピン番号」だけで、「:1」のように参照記号のない項目は含まれない
