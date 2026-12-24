---
id: TC-PARTS-003
title: 配置済みの部品の型番を変更できる
objective: ［型番/値］の適用を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/parts/part-number
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
図面の L1 を選択する
## Expect
［プロパティ］に［型番/値］が表示される

## Step
［型番/値］に「DEMO-LP-1」と入力し、［適用］をクリックする
## Expect
L1 の型番が DEMO-LP-1 になる
