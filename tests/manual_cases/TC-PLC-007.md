---
id: TC-PLC-007
title: 列数が誤ったCSVは読み込まれない
objective: 列が足りないCSVを選んだときに割付表が変わらないことを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/plc/import-csv
---
# Setup
- demo-conveyor.mdkproj を開いている
- PLC I/O割付表で PLC1 を選択している
- 1行だけで内容が「X0,手動送り」の bad.csv がある

# Test
## Step
［CSV読み込み…］をクリックし、bad.csv を選択する
## Expect
「1行目: 列数が2です」を含むエラーが表示され、表の内容は変わらない
