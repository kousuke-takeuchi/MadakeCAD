---
id: TC-REPORT-001
title: From-To電線リストをCSVに書き出せる
objective: From-To電線リストがCSVで書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/wire-list
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［From-To電線リスト］をクリックする
## Expect
［帳票の生成］の画面が開き、［帳票:］に［From-To電線リスト］が選択されている

## Step
［出力形式:］で［CSV］を選択し、［参照...］で保存先に wire-list.csv を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックする
## Expect
画面が閉じ、指定した場所にファイルが作成される

## Step
作成した wire-list.csv を開く
## Expect
見出し行に シート,From,To,嵌合相手,備考,線番,線色,線径sq,長さm,電線品番,ハーネス,ケーブル芯 が並び、2行目以降に端子から端子までの接続が出力されている。線色の列は、標準の色が日本語の色名で出力されている
