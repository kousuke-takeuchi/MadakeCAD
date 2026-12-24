---
id: TC-PARTS-004
title: 線色と線径から電線品番が表示される
objective: 電線品番表の引き当てを確認する
priority: high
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
電線を1本選択し、線色を［赤 (red)］、線径を［0.75 sq］にして［適用］をクリックする
## Expect
［品番 (自動)］に SAMPLE0001 が表示される

## Step
線径を［1.25 sq］にして［適用］をクリックする
## Expect
［品番 (自動)］に［表に無い組み合わせ］が表示される
