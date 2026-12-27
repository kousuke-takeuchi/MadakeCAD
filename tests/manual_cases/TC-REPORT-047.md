---
id: TC-REPORT-047
title: 長さのない接続が電線切断リストで空欄になる
objective: 長さがない接続を空欄にして件数を示すことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/wire-cut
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
［帳票:］で［電線切断リスト］を選択し、［出力形式:］で［CSV］を選択して、［参照...］で保存先に wire-cut.csv を指定する
## Expect
［帳票:］に［電線切断リスト］が選択され、［出力先:］に指定したパスが表示される

## Step
［生成］をクリックして、作成した wire-cut.csv を開く
## Expect
見出し行が 線番,From,To,電線品番,線色,線径sq,長さm,From端末処理,To端末処理,シート で、長さがない行の 長さm は空欄である（0は出力しない）。表の後ろに「長さ未入力: N件」があり、N は長さm が空欄の行数と同じである
