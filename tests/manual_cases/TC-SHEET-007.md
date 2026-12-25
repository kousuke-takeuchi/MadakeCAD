---
id: TC-SHEET-007
title: 用紙サイズと向きを変更できる
objective: 用紙が変わり要素の位置が変わらないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/paper-size
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［プロジェクト］タブの［用紙］をクリックし、［サイズ］で A4、［向き］で［縦］を選択して［保存］をクリックする
## Expect
用紙が A4 の縦になり、要素の座標は変わらない

## Step
［回路図］タブの［検証］をクリックする
## Expect
「用紙の外に配置された要素があります。」が表示される

## Step
［元に戻す］をクリックする
## Expect
用紙が A3 の横になる
