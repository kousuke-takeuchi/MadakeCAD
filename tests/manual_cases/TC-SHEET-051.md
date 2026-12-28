---
id: TC-SHEET-051
title: シート名の空欄と重複は確定できない
objective: 入力の誤りの表示を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/sheets/sheet-properties
---
# Setup
- demo-empty.mdkproj を開いている
- シートが2枚あり、名前が Sheet1 と Sheet2 である

# Test
## Step
Sheet2 のタブを右クリックして［シートのプロパティ...］を選択し、［シート名］を空欄にする
## Expect
「シート名を入力してください。」と表示され、［OK］と［適用］を選択できない
## Step
［シート名］に「Sheet1」と入力する
## Expect
「同じ名前のシートがあります。」と表示され、［OK］と［適用］を選択できない
