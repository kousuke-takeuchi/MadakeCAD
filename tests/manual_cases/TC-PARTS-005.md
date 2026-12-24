---
id: TC-PARTS-005
title: 入力した電線品番が表より優先される
objective: 手入力の品番の扱いを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/parts/wire-parts
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している
- madakecad-demo フォルダに demo-wire-parts.json があり、内容は [{"type":"set_wire_parts","wire_parts":[{"part_no":"SAMPLE0001","color":"red","sq":0.75}]}] である
- madake exec demo-wire-parts.json を実行している

# Test
## Step
線色が赤で線径が 0.75 sq の電線を選択する
## Expect
［品番 (自動)］に SAMPLE0001 が表示される

## Step
［電線品番］に「SAMPLE9999」と入力し、［適用］をクリックする
## Expect
［品番 (自動)］に SAMPLE9999 が表示される
