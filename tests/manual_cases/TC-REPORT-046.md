---
id: TC-REPORT-046
title: マークチューブデータに接続の両端が出力される
objective: 接続の端ごとに1行が出力されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/mark-tubes
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［From-To電線リスト］をクリックする
## Expect
［帳票の生成］の画面が開く

## Step
［帳票:］で［マークチューブデータ］を選択し、［出力形式:］で［CSV］を選択して、［参照...］で保存先に mark-tubes.csv を指定する
## Expect
［帳票:］に［マークチューブデータ］が選択され、［出力先:］に指定したパスが表示される

## Step
［生成］をクリックして、作成した mark-tubes.csv を開く
## Expect
見出し行が 線番,端子,行き先,シート,線色,線径sq,ケーブル芯,個数 で、1つの接続につき、端子と行き先が入れ替わった2行があり、個数は 1 である
