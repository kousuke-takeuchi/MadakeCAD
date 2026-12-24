---
id: TC-REPORT-010
title: 盤内部品配置表をCSVに書き出せる
objective: 盤内部品配置表がCSVで書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/panel-placement
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［パネル］タブをクリックし、［配置表］をクリックする
## Expect
［帳票の生成］の画面が開き、［帳票:］に［盤内部品配置表］が選択されている

## Step
［出力形式:］で［CSV］を選択し、［参照...］で保存先に panel.csv を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックする
## Expect
画面が閉じ、指定した場所にファイルが作成される

## Step
作成した panel.csv を開く
## Expect
見出し行に アイテム番号,参照記号,型番,X,Y,レール が並び、K1 と F1 の行が出力されている
