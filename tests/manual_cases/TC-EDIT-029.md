---
id: TC-EDIT-029
title: 接頭文字と複数選択の機能・位置を確認する
objective: 接頭文字の設定と、複数の部品への適用を確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/reference
---
# Setup
- 新規の図面を開いている
- 抵抗を2つ配置している（R1、R2）

# Test
## Step
［参照記号の形式］で［接頭文字］を［日本の慣用 (MC、CR、MCCB)］にして［保存］し、表示灯を配置する
## Expect
表示灯の参照記号が PL1 になり、R1 と R2 は変わらない

## Step
R1 と R2 を選択する
## Expect
［機能 (=)］と［位置 (+)］の欄と「入力した欄だけを、選択した 2 個に適用します。」が表示される

## Step
［位置 (+)］に MP1 を入力して［適用］をクリックし、R1 だけを選択する
## Expect
R1 の［位置 (+)］が MP1 になっている

## Step
［元に戻す］を1回クリックする
## Expect
R1 と R2 の位置が両方とも空に戻る
