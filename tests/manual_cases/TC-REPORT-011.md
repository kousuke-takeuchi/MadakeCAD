---
id: TC-REPORT-011
title: 盤内配線図をCSVに書き出せる
objective: 盤内配線図がCSVで書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/panel-wiring
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［パネル］タブをクリックし、［盤内配線図］をクリックする
## Expect
［帳票の生成］の画面が開き、［帳票:］に［盤内配線図］が選択されている

## Step
［出力形式:］で［CSV］を選択し、［参照...］で保存先に panel-wiring.csv を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックする
## Expect
画面が閉じ、指定した場所にファイルが作成される

## Step
作成した panel-wiring.csv を開く
## Expect
見出し行に 盤,機器,型番,端子,線番,行き先,線色,線径sq が並び、機器 K1 と F1 の行が出力されている。線色の列は、標準の色が日本語の色名で出力されている
