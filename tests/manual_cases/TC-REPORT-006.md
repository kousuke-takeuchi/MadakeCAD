---
id: TC-REPORT-006
title: 部品表でリレーのコイルと接点が1台になる
objective: 同じ参照記号のコイルと接点が1台として数えられることを確認する
priority: medium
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
［出力形式:］で［CSV］を選択し、［参照...］で保存先に bom-relay.csv を指定する
## Expect
［出力先:］に指定したパスが表示される

## Step
［生成］をクリックする
## Expect
画面が閉じ、指定した場所にファイルが作成される

## Step
作成した bom-relay.csv を開く
## Expect
型番 DEMO-RY-24 の行の参照記号が K1、数量が 1 で出力され、K1 の接点だけの行はない
