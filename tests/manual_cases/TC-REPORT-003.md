---
id: TC-REPORT-003
title: 端子接続図をPDFに書き出せる
objective: 端子接続図がPDFで書き出されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/reports/terminal-diagram
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［レポート］タブをクリックし、［端子接続図］をクリックする
## Expect
［帳票の生成］の画面の［出力形式:］に［図面シート (PDF)］だけが表示される

## Step
［対象:］で X1 を選択し、［参照...］で保存先に X1.pdf を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックし、作成した X1.pdf を開く
## Expect
左側に外部側、右側に内部側の接続先が描かれた X1 の端子接続図が表示される
