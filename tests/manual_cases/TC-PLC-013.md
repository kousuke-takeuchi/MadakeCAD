---
id: TC-PLC-013
title: 未保存の入力があるときはCSVの読み込み前に確認する
objective: 未保存の入力が、確認なしにCSVの内容で置き換わらないことを確認する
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
1行目の［信号名］に「確認用」と入力し、保存せずに［CSV読み込み…］をクリックして demo-plc-io.csv を選択する
## Expect
［未保存の変更］の画面が表示される

## Step
［キャンセル］をクリックする
## Expect
表は変わらず、1行目の信号名は「確認用」のままである

## Step
もう一度［CSV読み込み…］で demo-plc-io.csv を選択し、［保存しない］をクリックする
## Expect
1行目に X0 と手動送り、2行目に X1、リセット、盤面が表示される
