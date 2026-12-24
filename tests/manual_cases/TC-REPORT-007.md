---
id: TC-REPORT-007
title: ケーブルがないプロジェクトではケーブル一覧が見出し行だけになる
objective: ケーブル一覧がCSVで書き出されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/reports/cable-list
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［ケーブル一覧］をクリックする
## Expect
［帳票の生成］の画面が開き、［帳票:］に［ケーブル一覧］が選択されている

## Step
［出力形式:］で［CSV］を選択し、［参照...］で保存先に cable-list.csv を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックする
## Expect
画面が閉じ、指定した場所にファイルが作成される

## Step
作成した cable-list.csv を開く
## Expect
見出し行 ケーブル,型番,芯数,線径sq,長さm,From機器,To機器,使用芯,予備芯,シールド,シート だけが出力されている
