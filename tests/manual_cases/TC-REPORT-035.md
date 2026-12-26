---
id: TC-REPORT-035
title: 生成したI/O図面の未使用の点の接続先が母線の名前になる
objective: 部品を配置していない点に、隣の点の番号ではなく母線のネット名が出力されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/plc-io
---
# Setup
- demo-empty.mdkproj を開いている
- 入力のPLCモジュール PLC1 を配置し、I/O割付表に3行を登録している
- PLC1 のI/O図面を生成し、生成したシートに部品を追加していない

# Test
## Step
［レポート］タブの［PLC I/Oレポート］をクリックし、［出力形式:］で［CSV］を選択して plc-rail.csv を生成し、開く
## Expect
PLC1 の3行の接続先がすべて P24 で、PLC1:2 のようなモジュールの点の番号は出力されていない
