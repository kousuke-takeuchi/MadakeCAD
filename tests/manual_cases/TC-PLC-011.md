---
id: TC-PLC-011
title: 参照記号が重複したモジュールはI/Oレポートに表示される
objective: 2つのモジュールが同じ参照記号を使うと、I/Oレポートに重複と表示されることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/plc-io
---
# Setup
- demo-conveyor.mdkproj を開いている
- PLC1 の割付表に信号名を1行以上保存している
- 別のシートに2つ目のPLCモジュールを配置し、プロパティで参照記号を PLC1 に変更している

# Test
## Step
［レポート］タブの［PLC I/Oレポート］をクリックし、［出力形式:］で［CSV］を選択して、［生成］をクリックする
## Expect
作成されたCSVの「モジュール」の列が「PLC1 (重複)」になっている
