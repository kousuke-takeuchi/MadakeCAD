---
id: TC-REPORT-045
title: ハーネス境界の中の接続をハーネス表に書き出せる
objective: ハーネス表にハーネス名と、入らない接続の件数が出力されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/harness
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
「制御回路」シートで、［ハーネス］を使って配線1本を囲み、ハーネス名に H1 を指定する
## Expect
ハーネス境界が表示される

## Step
［レポート］タブをクリックし、［From-To電線リスト］をクリックする
## Expect
［帳票の生成］の画面が開く

## Step
［帳票:］で［ハーネス表］を選択し、［出力形式:］で［CSV］を選択して、［参照...］で保存先に harness.csv を指定する
## Expect
［帳票:］に［ハーネス表］が選択され、［出力先:］に指定したパスが表示される

## Step
［生成］をクリックして、作成した harness.csv を開く
## Expect
見出し行が ハーネス,シート,From,To,線番,線色,線径sq,長さm,電線品番,ケーブル芯,From端末処理,To端末処理 で、H1 の行がある。表の後ろに「ハーネスに入っていない接続」の件数がある
