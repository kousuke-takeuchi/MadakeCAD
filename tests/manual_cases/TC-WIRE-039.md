---
id: TC-WIRE-039
title: ほかの図で使用中の芯は予備に表示されない
objective: ［芯線割当］の予備の芯が、ケーブル全体で空いている芯だけになることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/cable
---
# Setup
- TC-WIRE-038 の準備と同じ方法で、参照記号が W1、芯数が3のケーブルの図を2つ作っている。1つ目の図は芯1と芯2、2つ目の図は芯3を使っている

# Test
## Step
1つ目のケーブルの線を選択し、［プロパティ］の［芯線割当］を確認する
## Expect
芯1と芯2だけが表示され、「予備」の行はない

## Step
［芯数］を4にして［適用］をクリックする
## Expect
芯4が「予備」と表示される
