---
id: TC-REPORT-002
title: 端子台1つのチャートをCSVに書き出せる
objective: 対象に選択した端子台だけがCSVに出力されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/terminal-chart
---
# Setup
- demo-conveyor.mdkproj を開いている
- ［表示言語］が日本語である
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子台チャート］をクリックする
## Expect
［帳票の生成］の画面が開く

## Step
［対象:］で X1 を選択し、［出力形式:］で［CSV］を選択する
## Expect
［対象:］に X1 が表示される

## Step
［参照...］で保存先に X1.csv を指定し、［生成］をクリックする
## Expect
指定した場所に X1.csv が作成される

## Step
作成した X1.csv を開く
## Expect
見出し行に 端子,Lv,内部側,線番,電線,外部側,ジャンパ が並び、端子1から6の行が出力されている。電線の列の線色は、標準の色が日本語の色名で出力されている
