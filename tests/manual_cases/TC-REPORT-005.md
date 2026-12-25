---
id: TC-REPORT-005
title: 部品表をCSVに書き出せる
objective: 部品表 (BOM)がCSVで書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/bom
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［部品表 (BOM)］をクリックする
## Expect
［帳票の生成］の画面が開き、［帳票:］に［部品表 (BOM)］が選択されている

## Step
［出力形式:］で［CSV］を選択し、［参照...］で保存先に bom.csv を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックする
## Expect
画面が閉じ、指定した場所にファイルが作成される

## Step
作成した bom.csv を開く
## Expect
見出し行に アイテム番号,参照記号,型番/値,シンボル,数量,メーカ,品名,単価,通貨,金額,購入先 が並び、DEMO-FU-2A の行にメーカ サンプル電機 が出力されている。シンボルの列には、シンボルの日本語名が出力されている

## Step
部品の行の参照記号の列を上から順に確認する
## Expect
部品の行が参照記号の英字、番号の順に並び、電線などの行はその後ろにある
