---
id: TC-PLC-006
title: CSVから割付表を読み込める
objective: 3列のCSVが選択中のモジュールの割付表に読み込まれることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/plc/import-csv
---
# Setup
- demo-conveyor.mdkproj を開いている
- PLC I/O割付表で PLC1 を選択している
- demo-plc-io.csv は見出し行「アドレス,信号名,コメント」、行「X0,手動送り,」、行「X1,リセット,盤面」を持つ

# Test
## Step
［CSV読み込み…］をクリックし、demo-plc-io.csv を選択する
## Expect
1行目に X0 と手動送り、2行目に X1、リセット、盤面が表示される
