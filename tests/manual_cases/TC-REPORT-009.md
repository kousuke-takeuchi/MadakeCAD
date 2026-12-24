---
id: TC-REPORT-009
title: PLC I/OレポートをCSVに書き出せる
objective: PLC I/OレポートがCSVで書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/plc-io
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- demo-plc-io.csv を使って PLC1 のI/O割付表を登録している

# Test
## Step
［レポート］タブをクリックし、［PLC I/Oレポート］をクリックする
## Expect
［帳票の生成］の画面が開き、［帳票:］に［PLC I/Oレポート］が選択されている

## Step
［出力形式:］で［CSV］を選択し、［参照...］で保存先に plc-io.csv を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックする
## Expect
画面が閉じ、指定した場所にファイルが作成される

## Step
作成した plc-io.csv を開く
## Expect
見出し行に モジュール,アドレス,信号名,接続先,線番,コメント が並び、PLC1 の行が出力されている
