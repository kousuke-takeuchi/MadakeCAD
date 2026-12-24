---
id: TC-PLC-003
title: PLCモジュールがないときは案内が表示される
objective: モジュールのないプロジェクトで割付表を開いたときの表示を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/plc/io-table
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［レポート］タブの［PLC I/O割付表］をクリックする
## Expect
「PLCモジュールがまだ置かれていません。」で始まる案内が表示され、［CSV読み込み…］と［I/O図面ページを生成］がクリックできない
