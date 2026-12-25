---
id: TC-SYM-006
title: ブロックを反転して配置する
objective: 配置中の反転を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/symbols/blocks
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［部品挿入］で［ブロック(汎用機器)］を選択し、左右で異なるピン名を入力して［配置］をクリックする
## Expect
仮表示がカーソルに付く

## Step
`X` キーを使い、図面をクリックする
## Expect
左右に反転したブロックが配置される
